//! Voice, camera and screen sharing for Fluxer's client.
//!
//! The pure call logic is `relay_fluxer_bridge::voice` (`CallController`,
//! voice states, private calls, call routes). This file is the only owner of
//! the call in `relay-web`: it gives the controller a real engine over
//! `MediaEngine` and `RtcSession`, turns the controller's `NetOut` into
//! `network::Command`, and feeds `network::Update` back. Sound never enters
//! the page; see `docs/fluxer-ui/voice-video-mapping.md`.

use super::{media, Area, Core, Outcome};
use crate::audio_settings::AudioCue;
use crate::network::{AdminMethod, Command, CommandOrigin, Update};
use relay_fluxer_bridge::voice::controller::{
    self, CallController, CallEngine, Cue, Ending, NetOut, Op4, Out, ShareRequest, SpeakingTracker, Target,
};
use relay_fluxer_bridge::voice::extras::{connection_event, Extras, ExtrasTracker, LineQuality};
use relay_fluxer_bridge::voice::host::{self, Device, DeviceKind, HostCall};
use relay_fluxer_bridge::voice::rest::{self as call_rest, Plan};
use relay_fluxer_bridge::voice::{self as pure, calls, states, HostEvent, VoiceTarget};
use relay_fluxer_bridge::world::Scope;
use relay_fluxer_bridge::{Ids, Request, Response};
use relay_protocol::{Bootstrap, PrivateCall, VoiceTicket};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_JOIN_SOUNDS: usize = 32;

pub(super) const AREA: Area = Area {
    name: "voice",
    rest,
    on_update,
    guild,
    op,
    invoke,
    tick,
    features: |features| features.voice = true,
    ..Area::NONE
};

/// `Update::VoiceJoined` / `VoiceEncryptionChanged`, passed to the engine.
pub(super) struct Joined {
    url: String,
    ticket: VoiceTicket,
    keys: Arc<crate::e2ee::CallKeys>,
    gateway: Option<crate::gateway_control::Config>,
}

/// `Update::RtcToken`, passed to the engine.
pub(super) struct Video {
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    ticket: relay_protocol::RtcTicket,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    keys: Arc<crate::e2ee::CallKeys>,
    /// Everyone in the room can change call keys without a restart.
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    in_place: bool,
}

/// The real engine: Relay's own sound and video, exactly as the egui app
/// drives them (`start_protected_voice_with_gateway`, `stop_media`,
/// `start_capture`).
pub(super) struct Engine {
    repaint: eframe::egui::Context,
    #[cfg(feature = "native-rtc")]
    rtc: Option<crate::rtc::RtcSession>,
    /// Screens and windows from the last `devices.screens`, by page id.
    sources: HashMap<String, crate::capture::CaptureSource>,
}

impl Engine {
    fn new(repaint: eframe::egui::Context) -> Self {
        Self {
            repaint,
            #[cfg(feature = "native-rtc")]
            rtc: None,
            sources: HashMap::new(),
        }
    }

    #[cfg(feature = "native-rtc")]
    fn start_source(&mut self, camera: bool, request: &ShareRequest) -> Result<(), String> {
        let Some(rtc) = self.rtc.as_ref().filter(|rtc| rtc.is_active()) else {
            return Err("Video is still connecting. Try again in a moment.".into());
        };
        let source = if camera {
            camera_source(request.source_id.as_deref())?
        } else {
            let id = request
                .source_id
                .as_deref()
                .ok_or("Choose a screen or window to share first.")?;
            self.sources
                .get(id)
                .cloned()
                .ok_or("That screen or window is no longer available. Choose it again.")?
        };
        let key = if camera {
            "camera_options"
        } else {
            "screen_options"
        };
        let mut options: crate::capture::CaptureOptions = media::prefs_get(key).unwrap_or_default();
        if !camera {
            // The picker's choices are remembered like the egui share options.
            // A whole screen has no sound of its own: that says nothing about
            // the next window.
            if source.kind == crate::capture::SourceKind::Window {
                options.application_audio = request.application_audio;
            }
            if options.codec != crate::capture::VideoCodecPreference::Hardware {
                options.layered_screen = request.layered;
            }
            let _ = media::prefs_set(key, &options);
        }
        options.application_audio &= !camera && source.kind == crate::capture::SourceKind::Window;
        if camera {
            rtc.start_camera(source, options)
        } else {
            rtc.start_screen(source, options)
        }
    }
}

#[cfg(feature = "native-rtc")]
fn camera_source(id: Option<&str>) -> Result<crate::capture::CaptureSource, String> {
    let cameras = crate::capture::enumerate_cameras()?;
    // Fluxer asks for its own saved camera, "default" unless one was picked in
    // its menu (which lists Relay's ids). An id Relay does not know means the
    // first camera, as in Discord, instead of "No camera was found".
    let chosen = id.and_then(|id| cameras.iter().position(|camera| camera.id == id));
    cameras
        .into_iter()
        .nth(chosen.unwrap_or(0))
        .ok_or_else(|| "No camera was found.".into())
}

impl CallEngine for Engine {
    type Joined = Joined;
    type Video = Video;
    type Keys = Arc<crate::e2ee::CallKeys>;

    fn rotate_keys(&mut self, keys: Self::Keys, immediate: bool) -> bool {
        let audio = media::if_engine(|engine| engine.rotate_call_keys(keys.clone(), immediate));
        #[cfg(feature = "native-rtc")]
        let video = self
            .rtc
            .as_ref()
            .is_none_or(|rtc| rtc.rotate_keys(keys, immediate));
        #[cfg(not(feature = "native-rtc"))]
        let video = true;
        audio == Some(true) && video
    }

    fn hold_keys(&mut self) -> bool {
        // Both stop, also when one of them cannot.
        let audio = media::if_engine(|engine| engine.hold_call_keys());
        #[cfg(feature = "native-rtc")]
        let video = self.rtc.as_ref().is_none_or(|rtc| rtc.hold_keys());
        #[cfg(not(feature = "native-rtc"))]
        let video = true;
        audio == Some(true) && video
    }

    fn video_ready(&self) -> bool {
        #[cfg(feature = "native-rtc")]
        return self.rtc.as_ref().is_some_and(|rtc| rtc.is_active());
        #[cfg(not(feature = "native-rtc"))]
        false
    }

    fn set_muted(&mut self, muted: bool) {
        let _ = media::with_engine(|engine| engine.set_muted(muted));
    }

    fn set_deafened(&mut self, deafened: bool) {
        let _ = media::with_engine(|engine| engine.set_deafened(deafened));
    }

    fn start_voice(&mut self, joined: Joined) -> Result<(), String> {
        let key = media::ptt_key();
        media::with_engine(|engine| {
            engine.stop_microphone_test();
            engine.set_device_following(true);
            engine.set_push_to_talk_key(key);
            engine.start_voice_with_gateway(&joined.url, joined.ticket, joined.keys, joined.gateway)
        })?
    }

    fn stop(&mut self) {
        #[cfg(feature = "native-rtc")]
        if let Some(rtc) = self.rtc.take() {
            rtc.cancel();
        }
        media::if_engine(|engine| {
            engine.update_ducking(false, false, 1.0);
            engine.stop_voice();
            engine.set_device_following(false);
            engine.stop_microphone_test();
        });
    }

    fn connected(&self) -> bool {
        media::if_engine(|engine| {
            engine.is_active() && {
                let stats = engine.network_stats();
                stats.udp_reachable || stats.tcp_active
            }
        })
        .unwrap_or(false)
    }

    fn play(&mut self, cue: Cue) {
        let cue = match cue {
            Cue::Mute => AudioCue::Mute,
            Cue::Unmute => AudioCue::Unmute,
            Cue::Deafen => AudioCue::Deafen,
            Cue::Undeafen => AudioCue::Undeafen,
            Cue::CallEnd => AudioCue::CallEnd,
            Cue::Moved => AudioCue::Moved,
        };
        let _ = media::with_engine(|engine| engine.play_tone(cue));
    }

    fn start_video(&mut self, video: Video) -> Result<(), String> {
        #[cfg(feature = "native-rtc")]
        {
            let rtc = crate::rtc::RtcSession::connect_with(
                video.ticket,
                self.repaint.clone(),
                video.keys,
                video.in_place,
            )?;
            media::if_engine(|engine| {
                rtc.set_application_audio_sink(engine.application_audio_sink())
            });
            self.rtc = Some(rtc);
            Ok(())
        }
        #[cfg(not(feature = "native-rtc"))]
        {
            let _ = (video, &self.repaint);
            Err("This build cannot show or send protected video.".into())
        }
    }

    fn start_camera(&mut self, request: &ShareRequest) -> Result<(), String> {
        #[cfg(feature = "native-rtc")]
        return self.start_source(true, request);
        #[cfg(not(feature = "native-rtc"))]
        {
            let _ = request;
            Err("This build cannot send video.".into())
        }
    }

    fn stop_camera(&mut self) {
        #[cfg(feature = "native-rtc")]
        if let Some(rtc) = &self.rtc {
            rtc.stop_camera();
        }
    }

    fn start_screen(&mut self, request: &ShareRequest) -> Result<(), String> {
        #[cfg(feature = "native-rtc")]
        return self.start_source(false, request);
        #[cfg(not(feature = "native-rtc"))]
        {
            let _ = request;
            Err("This build cannot share a screen.".into())
        }
    }

    fn stop_screen(&mut self) {
        #[cfg(feature = "native-rtc")]
        if let Some(rtc) = &self.rtc {
            rtc.stop_screen();
        }
    }

    fn set_user_volume(&mut self, user_id: &str, volume: f32) {
        media::if_engine(|engine| engine.set_user_volume(user_id, volume));
    }
}

/// Everything voice keeps between calls of its hooks. The bridge runs on one
/// thread, so it lives in a thread local.
struct Voice {
    call: CallController<Engine>,
    /// Voice states per server, to send only what changed.
    states: HashMap<String, states::Tracker>,
    calls: HashMap<String, calls::Tracker>,
    speaking: SpeakingTracker,
    extras: ExtrasTracker,
    /// Private call requests on their way: request id to server id.
    private_requests: HashMap<u64, String>,
    /// The server whose connection holds the call. The core runs commands
    /// only on its active server, and the page may have switched away to
    /// read another server, so call commands go out with `Core::on_server`.
    call_server: Option<String>,
    /// Who sat in which voice room at the last snapshot, for the join and
    /// leave sounds (`sound_cues::room_change`, as the egui app plays them).
    room_snapshot: Option<Bootstrap>,
    /// Custom per-member join sounds fetched for the current server URL.
    join_for: String,
    join_sounds: HashMap<String, (u64, Arc<Vec<f32>>)>,
    join_pending: HashSet<(String, u64)>,
    join_play_requested: Option<(String, u64, Instant)>,
    join_playback: Option<crate::voice_clips::Playback>,
    devices: Option<Result<crate::device_watch::DeviceWatch, String>>,
    last_extras: Option<Instant>,
    last_line: Option<Instant>,
    /// The room whose "you joined" sound has played (the egui app played
    /// the join sound once the call's sound was connected).
    joined_cue_for: Option<String>,
    /// Share picker pictures from the worker thread.
    thumbnails: Arc<SharePictures>,
    #[cfg(feature = "native-rtc")]
    last_sharing: [bool; 2],
    #[cfg(feature = "native-rtc")]
    video_retry_at: Option<Instant>,
    #[cfg(feature = "native-rtc")]
    video_retry_step: u32,
    #[cfg(feature = "native-rtc")]
    video_error: Option<String>,
    /// Call video on its way into the page.
    #[cfg(all(windows, feature = "native-rtc"))]
    video: super::video_frames::VideoOut,
}

impl Voice {
    fn new(repaint: eframe::egui::Context, self_user: String) -> Self {
        Self {
            call: CallController::new(Engine::new(repaint), self_user),
            states: HashMap::new(),
            calls: HashMap::new(),
            speaking: SpeakingTracker::default(),
            extras: ExtrasTracker::default(),
            private_requests: HashMap::new(),
            call_server: None,
            room_snapshot: None,
            join_for: String::new(),
            join_sounds: HashMap::new(),
            join_pending: HashSet::new(),
            join_play_requested: None,
            join_playback: None,
            devices: None,
            last_extras: None,
            last_line: None,
            joined_cue_for: None,
            thumbnails: Arc::default(),
            #[cfg(feature = "native-rtc")]
            last_sharing: [false; 2],
            #[cfg(feature = "native-rtc")]
            video_retry_at: None,
            #[cfg(feature = "native-rtc")]
            video_retry_step: 0,
            #[cfg(feature = "native-rtc")]
            video_error: None,
            #[cfg(all(windows, feature = "native-rtc"))]
            video: Default::default(),
        }
    }
}

/// Pictures the share-thumbnails worker made; a newer list stops an older worker.
#[derive(Default)]
struct SharePictures {
    round: std::sync::atomic::AtomicU64,
    done: std::sync::Mutex<Vec<(String, String)>>,
}

/// The server whose connection holds the call, while there is one.
pub(super) fn call_server() -> Option<String> {
    VOICE.with(|voice| voice.borrow().as_ref()?.call_server.clone())
}

thread_local! {
    static VOICE: RefCell<Option<Voice>> = const { RefCell::new(None) };
}

#[cfg(feature = "native-rtc")]
pub(super) fn screen_diagnostics() -> Option<crate::capture::CaptureDiagnostics> {
    VOICE.with(|slot| {
        let voice = slot.try_borrow().ok()?;
        let rtc = voice.as_ref()?.call.engine.rtc.as_ref()?;
        if !rtc.is_active() || !rtc.is_sharing(false) { return None; }
        rtc.source_diagnostics(false)
    })
}

/// Ends the call before the bridge's thread does. Left to the thread, this
/// would be dropped while Windows holds the lock every ending thread needs,
/// and it waits for threads of its own, so Relay would hang when it closes.
pub(super) fn shutdown() {
    let voice = VOICE.with(|slot| slot.borrow_mut().take());
    drop(voice);
}

fn with_voice<R>(core: &mut Core, run: impl FnOnce(&mut Core, &mut Voice) -> R) -> Option<R> {
    let mut voice = VOICE.with(|slot| slot.borrow_mut().take());
    if voice.is_none() {
        let now = core.now_ms();
        let self_user = core.engine().own_user(now)?["id"].as_str()?.to_owned();
        voice = Some(Voice::new(core.repaint_context().clone(), self_user));
    }
    let mut voice = voice?;
    let result = run(core, &mut voice);
    VOICE.with(|slot| *slot.borrow_mut() = Some(voice));
    Some(result)
}

fn now_unix(core: &Core) -> u64 {
    core.now_ms() / 1000
}

fn origin(core: &Core, server_id: &str) -> Option<CommandOrigin> {
    Some(CommandOrigin {
        url: core.server_url(server_id)?.to_owned(),
        server_id: server_id.to_owned(),
        user_id: core.server(server_id)?.user.id.clone(),
    })
}

fn video_capable(bootstrap: &Bootstrap) -> bool {
    bootstrap
        .capabilities
        .iter()
        .any(|capability| capability == "native-rtc-v1")
}

/// Carry out what the controller decided.
fn apply(core: &mut Core, voice: &mut Voice, outs: Vec<Out>) {
    for out in outs {
        match out {
            Out::Gateway(dispatch) => core.dispatch(dispatch),
            Out::Host(event) => core.deliver(&event.to_json()),
            Out::Net(net) => send(core, voice, net),
        }
    }
    if voice.call.server_id().is_none() && voice.call.joining().is_none() {
        voice.call_server = None;
        #[cfg(feature = "native-rtc")]
        {
            voice.video_retry_at = None;
            voice.video_retry_step = 0;
            voice.video_error = None;
        }
        #[cfg(all(windows, feature = "native-rtc"))]
        voice.video.reset(core);
    }
}

fn send(core: &mut Core, voice: &mut Voice, net: NetOut) {
    let result = match net {
        NetOut::Join {
            server_id,
            channel_id,
            request_id,
        } => {
            voice.call_server = Some(server_id.clone());
            core.network()
                .set_call_silence(voice.call.muted(), voice.call.deafened());
            let command = Command::JoinVoiceRequest {
                channel_id: channel_id.clone(),
                request_id,
            };
            let Err(response) = core.on_server(&server_id, command) else {
                return;
            };
            let outs = voice.call.on_join_failed(
                &channel_id,
                request_id,
                refusal(&response),
                Instant::now(),
            );
            return apply(core, voice, outs);
        }
        NetOut::Leave => {
            // egui `stop_media`: answers for the old call are stale now.
            core.network().invalidate_live_media();
            core.network().next_capture_generation(false);
            core.network().next_capture_generation(true);
            match voice.call_server.take() {
                Some(server_id) => core.on_server(&server_id, Command::LeaveVoice),
                None => core.send(Command::LeaveVoice),
            }
        }
        NetOut::State(state) => {
            core.network().set_call_silence(state.muted, state.deafened);
            let options =
                |key| media::prefs_get::<crate::capture::CaptureOptions>(key).unwrap_or_default();
            call_command(
                core,
                voice,
                Command::VoiceState(relay_protocol::VoiceState {
                    muted: state.muted,
                    deafened: state.deafened,
                    sharing: state.sharing,
                    camera: state.camera,
                    chosen_camera: state
                        .camera
                        .then(|| crate::video_quality::chosen(&options("camera_options"))),
                    chosen_screen: state
                        .sharing
                        .then(|| crate::video_quality::chosen(&options("screen_options"))),
                }),
            )
        }
        NetOut::VideoTicket {
            channel_id,
            request_id,
        } => call_command(
            core,
            voice,
            Command::RtcToken {
                channel_id,
                request_id,
            },
        ),
        NetOut::RestartMedia { channel_id } => {
            call_command(core, voice, Command::RestartCallMedia { channel_id })
        }
        NetOut::PrivateCall {
            server_id,
            call_id,
            body,
        } => {
            let Some(origin) = origin(core, &server_id) else {
                return core.deliver(&error_event("Relay is not connected to that server."));
            };
            let request_id = core.request_id();
            voice.private_requests.insert(request_id, server_id.clone());
            core.on_server(
                &server_id,
                Command::Admin {
                    origin,
                    method: AdminMethod::Post,
                    path: match call_id {
                        Some(id) => format!("/api/private-calls/{id}"),
                        None => "/api/private-calls".into(),
                    },
                    body,
                    request_id,
                },
            )
        }
    };
    if let Err(response) = result {
        core.deliver(&error_event(&refusal(&response)));
    }
}

fn refusal(response: &Response) -> String {
    response.body["message"]
        .as_str()
        .unwrap_or("Relay is busy. Try again.")
        .to_owned()
}

/// A command for the running call: on the call's server, wherever the page is.
fn call_command(core: &mut Core, voice: &Voice, command: Command) -> Result<(), Response> {
    match &voice.call_server {
        Some(server_id) => core.on_server(server_id, command),
        None => core.send(command),
    }
}

fn error_event(message: &str) -> Value {
    HostEvent::call(json!({"type": "error", "message": message})).to_json()
}

// ---- Gateway ----

/// Client op 4: join, leave, move, mute and deafen.
fn op(core: &mut Core, op: u8, data: &Value) -> bool {
    if op != 4 {
        return false;
    }
    let Ok(op4) = Op4::parse(data) else {
        return true;
    };
    with_voice(core, |core, voice| {
        let target = target_of(core, &op4);
        let outs = voice.call.on_op4(op4, target);
        apply(core, voice, outs);
    });
    true
}

fn target_of(core: &mut Core, op4: &Op4) -> Target {
    let Some(channel) = op4.channel_id.as_deref() else {
        return Target::Leave;
    };
    let resolved = pure::resolve_channel(&*core.ids(), channel);
    match resolved {
        Some(VoiceTarget::Room {
            server_id,
            channel_id,
        }) => match core.server(&server_id) {
            Some(bootstrap) => Target::Room {
                refusal: controller::join_refusal(bootstrap, &channel_id),
                server_id,
                channel_id,
            },
            None => Target::Unknown,
        },
        Some(VoiceTarget::Peer { server_id, peer }) => {
            let now = now_unix(core);
            match core.server(&server_id) {
                Some(bootstrap) => {
                    let own_user_id = bootstrap.user.id.clone();
                    let call = calls::call_with(bootstrap, &own_user_id, &peer, now).cloned();
                    Target::Peer {
                        server_id,
                        peer,
                        own_user_id,
                        call,
                    }
                }
                None => Target::Unknown,
            }
        }
        None => Target::Unknown,
    }
}

/// Voice states in READY, GUILD_CREATE and GUILD_SYNC.
fn guild(core: &mut Core, server_id: &str, guild: &mut Value) {
    let Some(bootstrap) = core.server(server_id).cloned() else {
        return;
    };
    let own_user_id = bootstrap.user.id.clone();
    let scope = Scope {
        server_id,
        own_user_id: &own_user_id,
        now_ms: core.now_ms(),
    };
    let own = VOICE.with(|slot| slot.borrow().as_ref()?.call.own_seat(server_id));
    let voice_states = states::guild_voice_states(&scope, core.ids(), &bootstrap, own.as_ref());
    if let Some(guild) = guild.as_object_mut() {
        guild.insert("voice_states".into(), Value::Array(voice_states));
    }
}

// ---- REST ----

fn rest(core: &mut Core, request: &Request) -> Option<Outcome> {
    let plan = call_rest::route(request, &*core.ids())?;
    let now = now_unix(core);
    Some(Outcome::Now(match plan {
        Plan::Now(response) => response,
        Plan::Eligibility { server_id, peer } => call_rest::eligibility(
            core.server(&server_id)
                .is_some_and(|bootstrap| call_rest::ringable(bootstrap, &peer)),
            core.server(&server_id)
                .is_some_and(|bootstrap| call_rest::busy(bootstrap, &peer, now)),
        ),
        // Joining the direct conversation (op 4) already placed the call.
        Plan::Ring { .. } => Response::no_content(),
        Plan::StopRinging { server_id, peer } => {
            stop_ringing(core, &server_id, &peer);
            Response::no_content()
        }
    }))
}

/// Decline a call to us, or cancel our own, without joining (Fluxer's
/// "decline" button sends no op 4).
fn stop_ringing(core: &mut Core, server_id: &str, peer: &str) {
    let now = now_unix(core);
    let Some((call_id, ours, people)) = core.server(server_id).and_then(|bootstrap| {
        let own = bootstrap.user.id.as_str();
        let people = bootstrap.capabilities.iter().any(|c| c == "people-v1");
        calls::call_with(bootstrap, own, peer, now)
            .filter(|call| call.state == "ringing")
            .map(|call| (call.id.clone(), call.caller_id == own, people))
    }) else {
        return;
    };
    // Declining a background Friends call never switches the active server.
    if !ours && people && core.active_server() != Some(server_id) {
        if let Some(origin) = origin(core, server_id) {
            let request_id = core.request_id();
            let _ = core.send(Command::DeclinePeopleCall {
                origin,
                call_id,
                request_id,
            });
            return;
        }
    }
    with_voice(core, |core, voice| {
        send(
            core,
            voice,
            NetOut::PrivateCall {
                server_id: server_id.to_owned(),
                call_id: Some(call_id),
                body: json!({"action": if ours { "cancel" } else { "decline" }}),
            },
        );
    });
}

// ---- Updates from Relay's core ----

fn on_update(core: &mut Core, update: &Update) {
    match update {
        Update::Connected { bootstrap, .. } | Update::AccountLoginComplete { bootstrap, .. } => {
            server_changed(core, &bootstrap.server_id.clone())
        }
        Update::Bootstrap(bootstrap) | Update::CommunityBootstrap { bootstrap, .. } => {
            server_changed(core, &bootstrap.server_id.clone())
        }
        Update::VoiceJoined {
            url,
            ticket,
            channel_id,
            request_id,
            keys,
            gateway,
        } => {
            let session_id = ticket.session_id;
            let joined = Joined {
                url: url.clone(),
                ticket: ticket.clone(),
                keys: keys.clone(),
                // The local gateway's request factories are copied, not shared.
                gateway: gateway.as_ref().and_then(|config| config.copy()),
            };
            with_voice(core, |core, voice| {
                #[cfg(feature = "native-rtc")]
                {
                    voice.video_retry_at = None;
                    voice.video_retry_step = 0;
                    voice.video_error = None;
                }
                let video = voice
                    .call
                    .server_id()
                    .and_then(|id| core.server(id))
                    .is_some_and(video_capable);
                let outs = voice
                    .call
                    .on_joined(channel_id, *request_id, session_id, joined, video);
                apply(core, voice, outs);
            });
        }
        Update::VoiceJoinFailed {
            channel_id,
            error,
            request_id,
        } => {
            with_voice(core, |core, voice| {
                let outs = voice
                    .call
                    .on_join_failed(channel_id, *request_id, error.clone(), Instant::now());
                apply(core, voice, outs);
            });
        }
        Update::VoiceCallFailed {
            channel_id,
            request_id,
            error,
            lost,
            ..
        } => {
            let ending = if *lost { Ending::Lost } else { Ending::Final };
            with_voice(core, |core, voice| {
                let outs = voice.call.on_call_failed(
                    channel_id,
                    *request_id,
                    error.clone(),
                    ending,
                    Instant::now(),
                );
                apply(core, voice, outs);
            });
        }
        Update::VoiceLeft => {
            with_voice(core, |core, voice| {
                let outs = voice.call.on_left();
                apply(core, voice, outs);
            });
        }
        Update::VoiceEncryptionPaused {
            channel_id, error, ..
        } => {
            with_voice(core, |core, voice| {
                let outs = voice.call.on_encryption_paused(channel_id, error.clone());
                apply(core, voice, outs);
            });
        }
        Update::VoiceEncryptionChanged {
            url,
            channel_id,
            ticket,
            keys,
            gateway,
        } => {
            let joined = Joined {
                url: url.clone(),
                ticket: ticket.clone(),
                keys: keys.clone(),
                // The local gateway's request factories are copied, not shared.
                gateway: gateway.as_ref().and_then(|config| config.copy()),
            };
            with_voice(core, |core, voice| {
                let video = voice
                    .call
                    .server_id()
                    .and_then(|id| core.server(id))
                    .is_some_and(video_capable);
                let outs = voice.call.on_encryption_changed(channel_id, joined, video);
                apply(core, voice, outs);
            });
        }
        Update::VoiceKeysRotated {
            channel_id,
            keys,
            immediate,
        } => {
            with_voice(core, |core, voice| {
                let outs = voice
                    .call
                    .on_keys_rotated(channel_id, keys.clone(), *immediate);
                apply(core, voice, outs);
            });
        }
        Update::VoiceKeysHeld { channel_id } => {
            with_voice(core, |core, voice| {
                let outs = voice.call.on_keys_held(channel_id);
                apply(core, voice, outs);
            });
        }
        Update::WhisperInvalidated { peer } => {
            media::if_engine(|engine| engine.invalidate_whisper(peer));
        }
        Update::WhisperKeys {
            origin: key_origin,
            channel_id,
            peer,
            keys,
        } => {
            with_voice(core, |core, voice| {
                let matches_call = voice.call.channel() == Some(channel_id.as_str())
                    && voice
                        .call
                        .server_id()
                        .and_then(|id| origin(core, id))
                        .as_ref()
                        == Some(key_origin);
                if !matches_call {
                    return;
                }
                match keys {
                    Ok(keys) => {
                        if let Some(Err(error)) =
                            media::if_engine(|engine| engine.install_whisper(peer, keys.clone()))
                        {
                            core.deliver(&error_event(&error));
                        }
                    }
                    Err(error) => {
                        core.deliver(&error_event(&format!("Whisper unavailable: {error}")));
                    }
                }
            });
        }
        Update::JoinSoundFetched {
            url,
            user_id,
            version,
            result,
        } => {
            with_voice(core, |_, voice| {
                voice.join_pending.remove(&(user_id.clone(), *version));
                if voice.join_for != *url {
                    return;
                }
                let Ok(samples) = result
                    .as_ref()
                    .map_err(Clone::clone)
                    .and_then(|bytes| {
                        relay_protocol::voice_clip::VoiceClip::validate_join_sound(bytes)
                            .map_err(str::to_string)
                    })
                    .and_then(|clip| crate::voice_clips::decode(&clip))
                else {
                    return;
                };
                let samples = Arc::new(samples);
                if voice.join_sounds.len() >= MAX_JOIN_SOUNDS {
                    voice.join_sounds.clear();
                }
                voice
                    .join_sounds
                    .insert(user_id.clone(), (*version, samples.clone()));
                if voice
                    .join_play_requested
                    .as_ref()
                    .is_some_and(|(u, v, at)| {
                        u == user_id && *v == *version && at.elapsed() < Duration::from_secs(5)
                    })
                {
                    voice.join_play_requested = None;
                    start_join_playback(voice, &samples);
                }
            });
        }
        Update::RtcToken {
            ticket,
            request_id,
            keys,
            in_place,
        } => {
            let video = Video {
                ticket: ticket.clone(),
                keys: keys.clone(),
                in_place: *in_place,
            };
            with_voice(core, |core, voice| {
                #[cfg(feature = "native-rtc")]
                {
                    voice.video_retry_at = None;
                }
                let outs = voice.call.on_video_ticket(*request_id, video);
                #[cfg(feature = "native-rtc")]
                if let Some(error) = extract_call_error(&outs) {
                    voice.video_error = Some(error);
                    schedule_video_retry(voice);
                }
                apply(core, voice, outs);
            });
        }
        Update::AdminResult { request_id, data } => {
            with_voice(core, |core, voice| {
                if voice.private_requests.remove(request_id).is_none() {
                    return;
                }
                let call = data.get("call").unwrap_or(data);
                if let Ok(call) = serde_json::from_value::<PrivateCall>(call.clone()) {
                    let outs = voice.call.on_private_call_reply(&call);
                    apply(core, voice, outs);
                }
            });
        }
        Update::RequestFailed { request_id, error } => {
            with_voice(core, |core, voice| {
                if voice.call.on_video_failed(*request_id) {
                    #[cfg(feature = "native-rtc")]
                    {
                        voice.video_error = Some(error.clone());
                        schedule_video_retry(voice);
                    }
                    return;
                }
                if voice.private_requests.remove(request_id).is_none() {
                    return;
                }
                core.deliver(&error_event(error));
                // The call could not be placed or answered: stop ringing.
                if voice.call.ringing_peer().is_some() {
                    let outs = voice.call.on_op4(
                        Op4 {
                            self_mute: voice.call.muted(),
                            self_deaf: voice.call.deafened(),
                            ..Op4::default()
                        },
                        Target::Leave,
                    );
                    apply(core, voice, outs);
                }
            });
        }
        _ => {}
    }
}

/// A new snapshot of one server: voice states, private calls, and a call
/// that was waiting to be answered.
fn server_changed(core: &mut Core, server_id: &str) {
    let Some(bootstrap) = core.server(server_id).cloned() else {
        return;
    };
    let own_user_id = bootstrap.user.id.clone();
    let now = calls::server_now(&bootstrap, now_unix(core));
    with_voice(core, |core, voice| {
        let scope = Scope {
            server_id,
            own_user_id: &own_user_id,
            now_ms: core.now_ms(),
        };
        let own = voice.call.own_seat(server_id);
        let mut dispatches = voice
            .states
            .entry(server_id.to_owned())
            .or_default()
            .update(&scope, core.ids(), &bootstrap, own.as_ref());
        dispatches.extend(voice.calls.entry(server_id.to_owned()).or_default().update(
            &scope,
            core.ids(),
            &bootstrap,
            now,
            own.as_ref(),
        ));
        for dispatch in dispatches {
            core.dispatch(dispatch);
        }
        let outs = voice.call.on_calls(&bootstrap.social.calls, now);
        apply(core, voice, outs);
        room_sound(core, voice, &bootstrap);
    });
}

/// Someone joined or left the room we are in: Relay's custom join sound (if
/// the member has one and join sounds are enabled) or built-in join/leave sound,
/// through Relay's output device and sound settings.
fn room_sound(core: &Core, voice: &mut Voice, bootstrap: &Bootstrap) {
    let next = Bootstrap {
        server_id: bootstrap.server_id.clone(),
        instance_id: bootstrap.instance_id.clone(),
        user: bootstrap.user.clone(),
        voice_members: bootstrap.voice_members.clone(),
        ..Bootstrap::default()
    };
    let previous = voice.room_snapshot.replace(next);
    if voice.call.server_id() != Some(bootstrap.server_id.as_str()) {
        return;
    }
    let Some(channel) = voice.call.channel().map(str::to_owned) else {
        return;
    };
    apply_saved_volumes(core, voice, bootstrap, &channel);
    let Some(previous) = previous else {
        return;
    };
    let joined = crate::sound_cues::joined_members(&previous, bootstrap, &channel);
    if !joined.is_empty() && play_join_sound(core, voice, bootstrap, &joined) {
        return;
    }
    // room_change ignores other servers, our own join or leave and reconnects.
    if let Some(cue) = crate::sound_cues::room_change(&previous, bootstrap, &channel) {
        let _ = media::with_engine(|engine| engine.play_tone(cue));
    }
}

fn play_join_sound(
    core: &Core,
    voice: &mut Voice,
    bootstrap: &Bootstrap,
    joined: &[String],
) -> bool {
    if !media::prefs_get::<bool>("join_sounds").unwrap_or(true) {
        return false;
    }
    let Some(url) = core.server_url(&bootstrap.server_id) else {
        return false;
    };
    if voice.join_for != url {
        voice.join_for = url.to_owned();
        voice.join_sounds.clear();
        voice.join_pending.clear();
    }
    let Some((user, version)) = joined.iter().find_map(|user| {
        bootstrap
            .assets
            .iter()
            .find(|a| a.kind == "join_sound" && &a.name == user)
            .map(|a| (user.clone(), a.version))
    }) else {
        return false;
    };
    if let Some((cached, samples)) = voice.join_sounds.get(&user) {
        if *cached == version {
            let samples = samples.clone();
            start_join_playback(voice, &samples);
            return true;
        }
    }
    voice.join_play_requested = Some((user.clone(), version, Instant::now()));
    if voice.join_pending.insert((user.clone(), version)) {
        let origin = CommandOrigin {
            url: url.to_owned(),
            server_id: bootstrap.server_id.clone(),
            user_id: bootstrap.user.id.clone(),
        };
        if core
            .send(Command::FetchJoinSound {
                origin,
                user_id: user.clone(),
                version,
            })
            .is_err()
        {
            voice.join_pending.remove(&(user, version));
        }
    }
    true
}

fn start_join_playback(voice: &mut Voice, samples: &[f32]) {
    let settings = media::audio_settings();
    let volume = settings.sound_volume * 2.0;
    voice.join_playback =
        crate::voice_clips::Playback::start(samples, settings.output_device.clone(), volume).ok();
}

/// The volumes saved per person (here or in the old app) for everyone in
/// the call's room, as the egui app applies them on every snapshot.
fn apply_saved_volumes(core: &Core, voice: &mut Voice, bootstrap: &Bootstrap, channel: &str) {
    let mut members = bootstrap
        .voice_members
        .iter()
        .filter(|member| member.channel_id == channel && member.user.id != bootstrap.user.id)
        .peekable();
    if members.peek().is_none() {
        return;
    }
    let saved: HashMap<String, f32> = media::prefs_get("peer_volumes").unwrap_or_default();
    for member in members {
        if let Some(volume) = saved.get(&peer_key(core, &bootstrap.server_id, &member.user.id)) {
            voice.call.set_user_volume(&member.user.id, *volume);
        }
    }
}

// ---- relay.invoke ----

fn invoke(core: &mut Core, id: u64, method: &str, params: &Value) -> bool {
    if !(method.starts_with("call.") || method.starts_with("devices.")) {
        return false;
    }
    let answer = match host::parse(method, params) {
        Ok(Some(call)) => with_voice(core, |core, voice| run_call(core, voice, call))
            .unwrap_or_else(|| Err("Relay is not signed in to a server yet.".into())),
        Ok(None) => {
            core.deliver(&json!({
                "kind": "result", "id": id, "ok": false,
                "error": {"code": "UNKNOWN_METHOD", "message": format!("Relay has no method {method}")}
            }));
            return true;
        }
        Err(error) => Err(error),
    };
    core.deliver(&match answer {
        Ok(value) => json!({"kind": "result", "id": id, "ok": true, "value": value}),
        Err(message) => json!({
            "kind": "result", "id": id, "ok": false,
            "error": {"code": "RELAY_REFUSED", "message": message}
        }),
    });
    true
}

fn run_call(core: &mut Core, voice: &mut Voice, call: HostCall) -> Result<Value, String> {
    match call {
        HostCall::SetMicrophoneEnabled(enabled) => {
            let outs = voice.call.set_microphone_enabled(enabled);
            apply(core, voice, outs);
        }
        HostCall::StartCamera(request) => return start_share(core, voice, true, &request),
        HostCall::StopCamera => {
            let outs = voice.call.set_source(true, None);
            apply(core, voice, outs);
        }
        HostCall::StartScreen(request) => return start_share(core, voice, false, &request),
        HostCall::StopScreen => {
            let outs = voice.call.set_source(false, None);
            apply(core, voice, outs);
        }
        HostCall::SetUserVolume { user, volume } => {
            let (server_id, user_id) = relay_user(core, &user)?;
            voice.call.set_user_volume(&user_id, volume);
            let mut volumes: HashMap<String, f32> =
                media::prefs_get("peer_volumes").unwrap_or_default();
            volumes.insert(peer_key(core, &server_id, &user_id), volume);
            media::prefs_set("peer_volumes", &volumes)?;
        }
        HostCall::UserVolumes(users) => {
            let saved: HashMap<String, f32> = media::prefs_get("peer_volumes").unwrap_or_default();
            let mut volumes = serde_json::Map::new();
            for user in users {
                // Someone Relay does not know has no saved volume.
                let Ok((server_id, user_id)) = relay_user(core, &user) else {
                    continue;
                };
                if let Some(volume) = saved.get(&peer_key(core, &server_id, &user_id)) {
                    volumes.insert(user, json!(volume));
                }
            }
            return Ok(json!({ "volumes": volumes }));
        }
        HostCall::SetWhisperTargets(users) => {
            let mut peers = Vec::new();
            for user in &users {
                peers.push(relay_user(core, user)?.1);
            }
            media::if_engine(|engine| match peers.as_slice() {
                [] => engine.select_whisper_group(Vec::new()),
                [one] => engine.select_whisper(one),
                _ => engine.select_whisper_group(peers.clone()),
            });
        }
        HostCall::SetPriority { user, on } => {
            let (server_id, user_id) = relay_user(core, &user)?;
            let mut priority: HashSet<String> =
                media::prefs_get("priority_speakers").unwrap_or_default();
            let key = peer_key(core, &server_id, &user_id);
            if on {
                priority.insert(key);
            } else {
                priority.remove(&key);
            }
            media::prefs_set("priority_speakers", &priority)?;
        }
        #[cfg(all(windows, feature = "native-rtc"))]
        HostCall::FrameAck { stream, slot } => voice.video.ack(&stream, slot),
        // Frames reach the page through WebView2 shared buffers (Windows only).
        #[cfg(not(all(windows, feature = "native-rtc")))]
        HostCall::FrameAck { .. } => {}
        HostCall::State => {
            voice.extras.reset();
            let state = voice.call.host_state();
            apply(core, voice, vec![state]);
            #[cfg(all(windows, feature = "native-rtc"))]
            voice.video.announce(core);
        }
        HostCall::DevicesList => return devices_list(),
        HostCall::DevicesSelect { kind, id } => {
            let mut settings = media::audio_settings();
            let input = matches!(&kind, DeviceKind::Input);
            match kind {
                DeviceKind::Input => settings.input_device = id,
                DeviceKind::Output => settings.output_device = id,
                // The camera is chosen per start (`call.startCamera {deviceId}`).
                DeviceKind::Camera => return Ok(Value::Null),
            }
            media::apply_audio(settings)?;
            super::relay_only::settings::device_selected(core, input);
            let list = devices_list()?;
            core.deliver(&json!({"kind": "event", "topic": "devices", "value": list}));
        }
        HostCall::DevicesScreens { thumbnails } => return screens(voice, thumbnails),
    }
    Ok(Value::Null)
}

/// A Fluxer user snowflake as (server id, Relay user id).
fn relay_user(core: &mut Core, snowflake: &str) -> Result<(String, String), String> {
    let key = Ids::relay_id(
        &*core.ids(),
        relay_fluxer_bridge::ids::Kind::User,
        snowflake,
    )
    .ok_or("Relay does not know that person.")?;
    let (server, user) = key
        .split_once('/')
        .ok_or("Relay does not know that person.")?;
    Ok((server.to_owned(), user.to_owned()))
}

/// egui `peer_volume_key`: per-person settings are kept per server and person.
fn peer_key(core: &Core, server_id: &str, user_id: &str) -> String {
    let scope = core
        .server_url(server_id)
        .zip(core.server(server_id))
        .map(|(url, bootstrap)| {
            crate::conversation_state::ConversationMemory::scope(url, &bootstrap.user.id)
        })
        .unwrap_or_else(|| server_id.to_owned());
    format!("{scope}\n{user_id}")
}

/// Older versions of Relay saved the name of a device. Relay uses the device
/// when only one has that name, so the menus mark that one too.
fn listed_device<'a>(
    saved: Option<&'a str>,
    labels: &'a std::collections::BTreeMap<String, String>,
    devices: &'a [String],
) -> Option<&'a str> {
    let saved = saved?;
    let mut named = devices
        .iter()
        .filter(|id| labels.get(*id).is_some_and(|label| label == saved));
    match (named.next(), named.next()) {
        (Some(id), None) => Some(id),
        _ => Some(saved),
    }
}

fn devices_list() -> Result<Value, String> {
    let audio = crate::media::enumerate_audio_devices()?;
    let settings = media::audio_settings();
    let named = |names: &[String], default: &Option<String>| -> Vec<Device> {
        names
            .iter()
            .map(|name| Device {
                id: name.clone(),
                label: audio.labels.get(name).cloned().unwrap_or_else(|| name.clone()),
                is_default: default.as_deref() == Some(name.as_str()),
                bluetooth: audio.bluetooth.contains(name),
            })
            .collect()
    };
    let cameras: Vec<Device> = crate::capture::enumerate_cameras()
        .unwrap_or_default()
        .into_iter()
        .map(|camera| Device {
            id: camera.id,
            label: camera.name,
            is_default: false,
            bluetooth: false,
        })
        .collect();
    Ok(host::device_inventory(
        &named(&audio.inputs, &audio.default_input),
        &named(&audio.outputs, &audio.default_output),
        &cameras,
        [
            listed_device(settings.input_device.as_deref(), &audio.labels, &audio.inputs),
            listed_device(settings.output_device.as_deref(), &audio.labels, &audio.outputs),
            None,
        ],
    ))
}

/// `devices.screens`: Fluxer's `DesktopSource` shape with Electron-style ids.
fn screens(voice: &mut Voice, thumbnails: bool) -> Result<Value, String> {
    let sources = crate::capture::enumerate_screen_sources()?;
    let mut list = Vec::new();
    voice.call.engine.sources.clear();
    let round = voice.thumbnails.round.fetch_add(1, Ordering::AcqRel) + 1;
    for source in sources {
        let rest = source
            .id
            .split_once(':')
            .map_or(source.id.as_str(), |(_, rest)| rest);
        let id = match source.kind {
            crate::capture::SourceKind::Window => format!("window:{rest}"),
            crate::capture::SourceKind::Monitor => format!("screen:{rest}"),
            crate::capture::SourceKind::Camera => continue,
        };
        list.push(json!({"id": id, "name": source.name}));
        voice.call.engine.sources.insert(id, source);
    }
    if thumbnails {
        // The list answers at once; the pictures follow as `thumbnails`
        // call events (see `thumbnails`), so the picker opens without waiting.
        let wanted: Vec<(String, crate::capture::CaptureSource)> = voice
            .call
            .engine
            .sources
            .iter()
            .map(|(id, source)| (id.clone(), source.clone()))
            .collect();
        let shared = voice.thumbnails.clone();
        let repaint = voice.call.engine.repaint.clone();
        let _ = std::thread::Builder::new()
            .name("share-thumbnails".into())
            .spawn(move || {
                for (id, source) in wanted {
                    if shared.round.load(Ordering::Acquire) != round {
                        return;
                    }
                    if let Some(url) = crate::share_thumbnails::data_url(&source) {
                        if let Ok(mut done) = shared.done.lock() {
                            done.push((id, url));
                        }
                        repaint.request_repaint();
                    }
                }
            });
    }
    Ok(Value::Array(list))
}

/// Share picker pictures grabbed since the last tick, into the page.
fn thumbnails(core: &mut Core, voice: &mut Voice) {
    let done = match voice.thumbnails.done.lock() {
        Ok(mut done) if !done.is_empty() => std::mem::take(&mut *done),
        _ => return,
    };
    let items: Vec<Value> = done
        .into_iter()
        .map(|(id, url)| json!({"id": id, "thumbnailDataUrl": url}))
        .collect();
    core.deliver(&HostEvent::call(json!({"type": "thumbnails", "items": items})).to_json());
}

// ---- Things that change without an update ----

fn watch_call_devices(core: &mut Core, voice: &mut Voice) {
    // Bridge ticks already arrive at least every 100 ms. Never enumerate
    // audio devices on the UI thread or switch to an unselected default.
    let watch = voice.devices.get_or_insert_with(|| crate::device_watch::DeviceWatch::start(Arc::new(|| {})));
    let change = watch.as_ref().map(|w| w.take()).unwrap_or_default();
    if let Some(Err(error)) = media::if_engine(|engine| {
        if !engine.is_active() {
            return Ok(());
        }
        let missing = engine.device_unavailable();
        // A device that is there but busy is retried by the engine itself.
        if engine.take_device_lost() || crate::device_follow::reopen(change, engine.active_settings(), missing) {
            engine.follow_device_change(engine.active_settings().clone())?;
        }
        Ok::<(), String>(())
    }) {
        core.deliver(&error_event(&error));
    }
}

fn tick(core: &mut Core) {
    let calling = VOICE.with(|slot| slot.borrow().as_ref().is_some_and(|voice| voice.call.calling()));
    super::relay_only::sounds::ring_back(core, calling);
    // Nothing to watch outside a call; never create the engine here.
    let active = VOICE.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|voice| voice.call.channel().is_some() || voice.call.joining().is_some())
    });
    if !active {
        VOICE.with(|slot| {
            if let Some(voice) = slot.borrow_mut().as_mut() {
                voice.joined_cue_for = None;
                voice.last_extras = None;
                voice.devices = None;
            }
        });
        return;
    }
    with_voice(core, |core, voice| {
        watch_call_devices(core, voice);
        own_join_sound(voice);
        thumbnails(core, voice);
        speaking(core, voice);
        // A busy bridge can process hundreds of UI events a second. Avoid
        // rebuilding the priority and whisper lists for each event.
        if voice.last_extras.is_none_or(|at| at.elapsed() >= Duration::from_millis(150)) {
            voice.last_extras = Some(Instant::now());
            extras(core, voice);
        }
        connection_line(core, voice);
        engine_errors(core, voice);
        let outs = voice.call.watch_connection(Instant::now());
        apply(core, voice, outs);
        #[cfg(feature = "native-rtc")]
        video_retry(core, voice);
        #[cfg(feature = "native-rtc")]
        sources_ended(core, voice);
        #[cfg(all(windows, feature = "native-rtc"))]
        video(core, voice);
    });
}

/// Newest decoded camera and screen frames into the page.
#[cfg(all(windows, feature = "native-rtc"))]
fn video(core: &mut Core, voice: &mut Voice) {
    let server_id = voice.call.server_id().map(str::to_owned);
    match (server_id, voice.call.engine.rtc.as_ref()) {
        (Some(server_id), Some(rtc)) if rtc.is_active() => {
            // The native receiver drops subscriptions and cached pixels while
            // hidden. Outgoing capture, audio and their keys stay live.
            rtc.set_video_visible(crate::web_shell::video_visible());
            voice.video.tick(core, &server_id, rtc);
        }
        _ => voice.video.reset(core),
    }
}

/// Our own join sound, once per room, when the call's sound is connected.
fn own_join_sound(voice: &mut Voice) {
    let channel = voice.call.channel().map(str::to_owned);
    if channel.is_none() || channel == voice.joined_cue_for {
        if channel.is_none() {
            voice.joined_cue_for = None;
        }
        return;
    }
    if !voice.call.engine.connected() {
        return;
    }
    voice.joined_cue_for = channel;
    let _ = media::with_engine(|engine| engine.play_tone(AudioCue::Join));
}

fn speaking(core: &mut Core, voice: &mut Voice) {
    let Some(server_id) = voice.call.server_id().map(str::to_owned) else {
        return;
    };
    let Some((speaking, transmitting)) = media::if_engine(|engine| {
        let speaking = engine.speaking_users();
        let transmitting = engine.is_transmitting();
        let audio = engine.active_settings();
        engine.update_ducking(
            audio.ducking_enabled,
            voice.call.channel().is_some() && (!speaking.is_empty() || transmitting),
            audio.ducking_volume,
        );
        (speaking, transmitting)
    }) else {
        return;
    };
    let own = core
        .server(&server_id)
        .map(|bootstrap| bootstrap.user.id.clone());
    let mut users: Vec<String> = Vec::new();
    for user in speaking.iter().chain(own.iter().filter(|_| transmitting)) {
        // The page knows us by the "self" key (world::Scope::user_id), so our
        // own id must be looked up there, or our own ring never lights.
        let key = if own.as_deref() == Some(user.as_str()) {
            relay_fluxer_bridge::world::OWN_USER_KEY.to_owned()
        } else {
            format!("{server_id}/{user}")
        };
        if let Some(snowflake) =
            Ids::existing(&*core.ids(), relay_fluxer_bridge::ids::Kind::User, &key)
        {
            users.push(snowflake);
        }
    }
    if let Some(event) = voice.speaking.update(users) {
        core.deliver(&event.to_json());
    }
}

fn extras(core: &mut Core, voice: &mut Voice) {
    let Some(server_id) = voice.call.server_id().map(str::to_owned) else {
        return;
    };
    let Some(bootstrap) = core.server(&server_id) else {
        return;
    };
    let channel = voice.call.channel().map(str::to_owned);
    let priority_keys: HashSet<String> = media::prefs_get("priority_speakers").unwrap_or_default();
    // Priority speakers are the people in this room marked by the person.
    let members: Vec<String> = bootstrap
        .voice_members
        .iter()
        .filter(|member| Some(&member.channel_id) == channel.as_ref())
        .map(|member| member.user.id.clone())
        .collect();
    let priority: Vec<String> = members
        .iter()
        .filter(|user| priority_keys.contains(&peer_key(core, &server_id, user)))
        .cloned()
        .collect();
    let peer_set: BTreeSet<String> = members
        .iter()
        .filter(|user| user.as_str() != bootstrap.user.id.as_str())
        .cloned()
        .collect();
    let Some((whisper_enabled, targets, ready, prepare_peers)) = media::if_engine(|engine| {
        engine.set_priority_users(priority.clone());
        engine.retain_whisper_peers(&peer_set);
        let enabled = engine.active_settings().whisper_enabled;
        let mut prepare = Vec::new();
        if enabled {
            for peer in &peer_set {
                if engine.prepare_whisper(peer) {
                    prepare.push(peer.clone());
                }
            }
        }
        let targets = engine.whisper_targets();
        let ready =
            !targets.is_empty() && targets.iter().all(|target| engine.whisper_ready(target));
        (enabled, targets, ready, prepare)
    }) else {
        return;
    };
    if let (Some(channel_id), Some(call_origin)) = (&channel, origin(core, &server_id)) {
        for peer in prepare_peers {
            let _ = call_command(
                core,
                voice,
                Command::PrepareWhisper {
                    origin: call_origin.clone(),
                    channel_id: channel_id.clone(),
                    peer,
                },
            );
        }
    }
    let snowflake = |core: &mut Core, user: &String| {
        Ids::existing(
            &*core.ids(),
            relay_fluxer_bridge::ids::Kind::User,
            &format!("{server_id}/{user}"),
        )
    };
    let screen: crate::capture::CaptureOptions =
        media::prefs_get("screen_options").unwrap_or_default();
    let now = Extras {
        whisper_enabled,
        whisper_key: "F8".into(),
        whisper_targets: targets
            .iter()
            .filter_map(|user| snowflake(core, user))
            .collect(),
        whisper_ready: ready,
        priority: priority
            .iter()
            .filter_map(|user| snowflake(core, user))
            .collect(),
        hardware_screen: screen.codec == crate::capture::VideoCodecPreference::Hardware,
        share_application_audio: screen.application_audio,
        share_layered: screen.layered_screen,
    };
    if let Some(event) = voice.extras.update(now) {
        core.deliver(&event.to_json());
    }
}

fn connection_line(core: &mut Core, voice: &mut Voice) {
    if voice
        .last_line
        .is_some_and(|last| last.elapsed() < Duration::from_secs(1))
    {
        return;
    }
    voice.last_line = Some(Instant::now());
    let Some(url) = voice
        .call
        .server_id()
        .and_then(|id| core.server_url(id))
        .map(str::to_owned)
    else {
        return;
    };
    let Some(stats) =
        media::if_engine(|engine| engine.is_active().then(|| engine.network_stats())).flatten()
    else {
        return;
    };
    crate::connection_path::observe(&url, core.repaint_context());
    let status = crate::voice_connection::Status::from_stats(&stats);
    let quality = match status.quality() {
        crate::connection_path::Quality::Good => LineQuality::Good,
        crate::connection_path::Quality::Fair => LineQuality::Fair,
        crate::connection_path::Quality::Poor => LineQuality::Poor,
        crate::connection_path::Quality::Unknown => LineQuality::Unknown,
    };
    let path = crate::connection_path::latest(&url).map_or(crate::connection_path::PathKind::Unknown, |path| path.kind);
    let headline = status.headline_for(crate::connection_path::transport_for(&url), path);
    let event = connection_event(&headline, quality, &status.explanation(&stats));
    core.deliver(&event.to_json());
}

fn engine_errors(core: &mut Core, _voice: &mut Voice) {
    if let Some(error) = media::if_engine(|engine| engine.take_error()).flatten() {
        core.deliver(&error_event(&error));
    }
    #[cfg(feature = "native-rtc")]
    if let Some(error) = _voice
        .call
        .engine
        .rtc
        .as_ref()
        .and_then(|rtc| rtc.take_error())
    {
        // A connection that ended is opened again (`video_retry`), and a share
        // waits for it. Only a share that fails by itself is news.
        let ended = !_voice.call.engine.video_ready();
        if !ended || _voice.video_retry_step == 3 {
            core.deliver(&error_event(&error));
        }
        _voice.video_error = Some(error);
    }
}

fn extract_call_error(outs: &[Out]) -> Option<String> {
    outs.iter().find_map(|out| match out {
        Out::Host(event) if event.topic == "call" && event.value["type"] == "error" => {
            event.value["message"].as_str().map(str::to_owned)
        }
        _ => None,
    })
}

fn start_share(
    core: &mut Core,
    voice: &mut Voice,
    camera: bool,
    request: &ShareRequest,
) -> Result<Value, String> {
    #[cfg(feature = "native-rtc")]
    {
        crate::rtc::RtcSession::discard_ended(&mut voice.call.engine.rtc);
        if voice.call.engine.rtc.is_none() && voice.call.video_request_id().is_none() {
            let video_ok = voice
                .call
                .server_id()
                .and_then(|id| core.server(id))
                .is_some_and(video_capable);
            let retry_outs = voice.call.reconnect_video(video_ok);
            if !retry_outs.is_empty() {
                voice.video_retry_at = None;
                apply(core, voice, retry_outs);
            }
        }
    }
    let outs = voice.call.set_source(camera, Some(request));
    let err = extract_call_error(&outs);
    apply(core, voice, outs);
    match err {
        #[cfg_attr(not(feature = "native-rtc"), allow(unused_mut))]
        Some(mut message) => {
            #[cfg(feature = "native-rtc")]
            if voice.call.engine.rtc.is_none() {
                if let Some(reason) = &voice.video_error {
                    message = format!("{message} ({reason})");
                }
            }
            Err(message)
        }
        None => Ok(Value::Null),
    }
}

#[cfg(feature = "native-rtc")]
fn schedule_video_retry(voice: &mut Voice) {
    let delay_secs = match voice.video_retry_step {
        0 => 2,
        1 => 4,
        2 => 8,
        _ => 15,
    };
    voice.video_retry_step = voice.video_retry_step.saturating_add(1);
    voice.video_retry_at = Some(Instant::now() + Duration::from_secs(delay_secs));
}

#[cfg(feature = "native-rtc")]
fn video_retry(core: &mut Core, voice: &mut Voice) {
    crate::rtc::RtcSession::discard_ended(&mut voice.call.engine.rtc);
    if voice
        .call
        .engine
        .rtc
        .as_ref()
        .is_some_and(|rtc| rtc.is_active())
    {
        voice.video_retry_at = None;
        voice.video_retry_step = 0;
        voice.video_error = None;
        return;
    }
    if voice.call.channel().is_none()
        || voice.call.paused()
        || voice.call.engine.rtc.is_some()
        || voice.call.video_request_id().is_some()
    {
        return;
    }
    let video_ok = voice
        .call
        .server_id()
        .and_then(|id| core.server(id))
        .is_some_and(video_capable);
    if !video_ok {
        return;
    }
    let Some(retry_at) = voice.video_retry_at else {
        schedule_video_retry(voice);
        return;
    };
    if Instant::now() < retry_at {
        return;
    }
    voice.video_retry_at = None;
    let outs = voice.call.reconnect_video(true);
    apply(core, voice, outs);
}

/// A shared window closed or a camera was unplugged: tell everyone.
#[cfg(feature = "native-rtc")]
fn sources_ended(core: &mut Core, voice: &mut Voice) {
    for camera in [false, true] {
        let sharing = voice
            .call
            .engine
            .rtc
            .as_ref()
            .is_some_and(|rtc| rtc.is_sharing(camera) || rtc.is_source_starting(camera));
        let was = std::mem::replace(&mut voice.last_sharing[usize::from(camera)], sharing);
        if was && !sharing {
            // The connection took the capture with it, or the capture stopped
            // on its own (the window was closed). Only the first comes back.
            if voice.call.engine.video_ready() {
                let outs = voice.call.source_ended(camera);
                apply(core, voice, outs);
            } else {
                voice.call.video_lost();
            }
        }
    }
    let outs = voice
        .call
        .resume_sources(Instant::now(), voice.video_error.as_deref());
    apply(core, voice, outs);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// A call watches the sound devices from a thread of its own, and dropping
    /// it waits for that thread.
    #[test]
    fn the_bridge_can_end_while_it_holds_a_call() {
        let (ended, end) = mpsc::channel();
        std::thread::spawn(move || {
            let bridge = std::thread::spawn(|| {
                let mut voice = Voice::new(Default::default(), "1".into());
                voice.devices = Some(crate::device_watch::DeviceWatch::start(Arc::new(|| {})));
                VOICE.with(|slot| *slot.borrow_mut() = Some(voice));
                shutdown();
            });
            let _ = ended.send(bridge.join().is_ok());
        });
        let result = end.recv_timeout(Duration::from_secs(20));
        if result == Err(mpsc::RecvTimeoutError::Timeout) {
            // Windows lets no other thread end now, so a panic would hang too.
            eprintln!("the bridge's thread hangs");
            std::process::abort();
        }
        assert_eq!(result, Ok(true));
    }
}
