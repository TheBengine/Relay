//! The call, without a UI.
//!
//! In the egui client `App` drives the call (`join_voice`,
//! `start_protected_voice_with_gateway`, `request_video_connection`,
//! `toggle_mute`, `stop_media`, `answer_private_call`, `finish_private_call`).
//! `relay-web` has no `App`, so this state machine takes the same steps in the
//! same order. Devices, Opus, RNNoise and the SFU sit behind `CallEngine`; the
//! wiring's engine wraps `MediaEngine` and `RtcSession`, tests use a fake.

use super::{states, HostEvent};
use crate::Dispatch;
use relay_protocol::PrivateCall;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Sounds the engine plays itself (`media::AudioCue`), so the page never
/// plays a second copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Mute,
    Unmute,
    Deafen,
    Undeafen,
    CallEnd,
    /// Straight from one room into another.
    Moved,
}

/// What Fluxer's camera button or screen share picker asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareRequest {
    /// Screen or window id from `devices.screens`, or a camera id.
    pub source_id: Option<String>,
    /// Relay extra: share the application's own sound with the screen.
    pub application_audio: bool,
    /// Relay extra: one layered VP9 stream (SVC) for slow viewers.
    pub layered: bool,
}

pub trait CallEngine {
    /// `Update::VoiceJoined` payload (url, ticket, keys, gateway), passed through.
    type Joined;
    /// `Update::RtcToken` payload (ticket, keys), passed through.
    type Video;
    /// `Update::VoiceKeysRotated` payload, passed through.
    type Keys;

    fn set_muted(&mut self, muted: bool);
    fn set_deafened(&mut self, deafened: bool);
    fn start_voice(&mut self, joined: Self::Joined) -> Result<(), String>;
    /// Stops voice, video and capture, like egui `stop_media`.
    fn stop(&mut self);
    /// Audio reaches the server (UDP or the TCP fallback).
    fn connected(&self) -> bool;
    fn play(&mut self, cue: Cue);
    /// New call keys for the running voice and video. False when they cannot
    /// take them, and the call's media has to restart.
    fn rotate_keys(&mut self, keys: Self::Keys, immediate: bool) -> bool;
    /// Send and play nothing until `rotate_keys`; devices and captures stay
    /// open. False when the call's media has to restart.
    fn hold_keys(&mut self) -> bool;
    fn start_video(&mut self, video: Self::Video) -> Result<(), String>;
    /// The video connection is up, so a camera or screen can start.
    fn video_ready(&self) -> bool;
    fn start_camera(&mut self, request: &ShareRequest) -> Result<(), String>;
    fn stop_camera(&mut self);
    fn start_screen(&mut self, request: &ShareRequest) -> Result<(), String>;
    fn stop_screen(&mut self);
    fn set_user_volume(&mut self, user_id: &str, volume: f32);
}

/// What the wiring sends to `network::Network`.
#[derive(Clone, Debug, PartialEq)]
pub enum NetOut {
    /// `Command::JoinVoiceRequest` on that server's connection.
    Join {
        server_id: String,
        channel_id: String,
        request_id: u64,
    },
    /// `Command::LeaveVoice`.
    Leave,
    /// `Command::VoiceState`; the wiring adds the chosen video quality.
    State(VoiceStateOut),
    /// `Command::RtcToken`.
    VideoTicket { channel_id: String, request_id: u64 },
    /// `Command::RestartCallMedia`: the engine could not take new call keys.
    RestartMedia { channel_id: String },
    /// `Command::Admin` POST: `/api/private-calls` with `{"peer_id"}` when
    /// `call_id` is `None`, else `/api/private-calls/{id}` with `{"action"}`.
    PrivateCall {
        server_id: String,
        call_id: Option<String>,
        body: Value,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceStateOut {
    pub muted: bool,
    pub deafened: bool,
    pub sharing: bool,
    pub camera: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Net(NetOut),
    Gateway(Dispatch),
    Host(HostEvent),
}

/// Client op 4 (VOICE_STATE_UPDATE), as `GatewaySocket.buildVoiceStatePayload` sends it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Op4 {
    pub guild_id: Option<String>,
    pub channel_id: Option<String>,
    pub connection_id: Option<String>,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub viewer_stream_keys: Option<Vec<String>>,
}

impl Op4 {
    pub fn parse(d: &Value) -> Result<Op4, String> {
        let text = |key: &str| match d.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(format!("{key} is not a string")),
        };
        let flag = |key: &str| d.get(key).and_then(Value::as_bool).unwrap_or(false);
        let viewer_stream_keys =
            d.get("viewer_stream_keys")
                .and_then(Value::as_array)
                .map(|keys| {
                    keys.iter()
                        .filter_map(Value::as_str)
                        .take(64)
                        .map(str::to_owned)
                        .collect()
                });
        Ok(Op4 {
            guild_id: text("guild_id")?,
            channel_id: text("channel_id")?,
            connection_id: text("connection_id")?,
            self_mute: flag("self_mute"),
            self_deaf: flag("self_deaf"),
            viewer_stream_keys,
        })
    }
}

/// Op 4's target after the wiring looked it up in `World`.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Leave,
    /// A community voice room. `refusal` is Relay's reason not to join
    /// (`join_refusal`), checked before anything is sent.
    Room {
        server_id: String,
        channel_id: String,
        refusal: Option<String>,
    },
    /// A direct conversation: a private call with `peer`. `call` is the live
    /// call with that person, if there is one (`calls::call_with`).
    Peer {
        server_id: String,
        peer: String,
        own_user_id: String,
        call: Option<PrivateCall>,
    },
    /// The snowflake names nothing Relay knows.
    Unknown,
}

/// Relay's own reasons a room cannot be joined, in its own words.
pub fn join_refusal(bootstrap: &relay_protocol::Bootstrap, channel_id: &str) -> Option<String> {
    if bootstrap.host_paused {
        return Some("This community is moving to another host. Voice rooms open again when the move is done.".into());
    }
    match bootstrap
        .channels
        .iter()
        .find(|entry| entry.id == channel_id)
    {
        None => Some("This voice room no longer exists.".into()),
        Some(entry) if !entry.can_join => {
            Some("You can view this voice room, but do not have permission to join.".into())
        }
        Some(_) => None,
    }
}

/// The same rules as `relay-client`'s `voice_ui_state` (kept in step by the
/// tests in both crates).
fn should_join(current: Option<&str>, pending: Option<&str>, requested: &str) -> bool {
    current != Some(requested) && pending != Some(requested)
}

fn accepts_join(pending: Option<&str>, expected: u64, room: &str, ack: u64) -> bool {
    pending == Some(room) && expected == ack
}

fn accepts_call_failure(
    current: Option<&str>,
    attempt: Option<u64>,
    joining: bool,
    room: &str,
    request: u64,
) -> bool {
    !joining && current == Some(room) && attempt == Some(request)
}

/// A private call that is set up but not joined yet.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ringing {
    server_id: String,
    peer: String,
    own_user_id: String,
    /// Known once the server answered or the bootstrap listed it.
    call_id: Option<String>,
    /// We placed the call (so leaving cancels it rather than declining).
    ours: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ActivePrivate {
    server_id: String,
    call_id: String,
}

/// How long a camera or screen waits for the video connection.
const FIRST_START_WAIT: Duration = Duration::from_secs(30);
const RESUME_WAIT: Duration = Duration::from_secs(90);
/// Restarts of one share before Relay stops trying, so a share that breaks
/// the video connection cannot do it forever.
const MAX_RESUMES: usize = 4;
const RESUME_WINDOW: Duration = Duration::from_secs(120);

/// The network layer and the sound engine each repair a lost connection in
/// place for about 35 seconds. After that the call is joined again from the
/// start, for as long as someone who lost the connection still expects to be
/// in it. A microphone never comes back later than this.
const SOUND_LOST_AFTER: Duration = Duration::from_secs(40);
/// The page hears that the sound is gone after this long, not at every hiccup.
const SOUND_GONE_AFTER: Duration = Duration::from_secs(2);
const REJOIN_WINDOW: Duration = Duration::from_secs(5 * 60);
/// A join that must wait for its server is dropped without an answer when the
/// server stays away (`Core::on_server`, 30 seconds).
const JOIN_ANSWER: Duration = Duration::from_secs(45);
const REJOINING: &str = "The connection was lost. Relay is joining the call again.";

/// The call is being joined again after its connection was lost.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rejoin {
    since: Instant,
    attempts: u32,
    /// When the next join is sent; `None` while one is on its way.
    next: Option<Instant>,
    /// When the join that is on its way was sent.
    sent: Instant,
}

/// Why the server or the network layer ended a running call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The connection was lost. The person did not leave.
    Lost,
    /// Removed, moved to another device, or not allowed any more.
    Final,
}

/// A camera or screen the person turned on and has not turned off. It outlives
/// the video connection: after a restart or a lost connection Relay starts the
/// same source again, and the others keep the tile meanwhile.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Share {
    request: ShareRequest,
    running: bool,
    /// Has been live before (so this is a resume).
    was_live: bool,
    waiting_since: Option<Instant>,
    resumes: VecDeque<Instant>,
}

pub struct CallController<E: CallEngine> {
    pub engine: E,
    /// Fluxer snowflake of the signed-in user.
    self_user: String,
    server_id: Option<String>,
    channel: Option<String>,
    joining: Option<String>,
    /// Fluxer ids for our own voice state.
    fluxer_guild: Option<String>,
    fluxer_channel: Option<String>,
    request: u64,
    attempt: Option<u64>,
    session_id: Option<u64>,
    video_request: Option<(u64, u64)>,
    next_request: u64,
    muted: bool,
    deafened: bool,
    screen: Option<Share>,
    camera: Option<Share>,
    /// The call's server carries video.
    video_capable: bool,
    paused: Option<String>,
    rejoin: Option<Rejoin>,
    /// Since when the call has had no sound connection.
    silent_since: Option<Instant>,
    /// When the connection last was good for a while, and the last look at it.
    /// A computer that slept looks after a long gap, and may then still see
    /// the state from before it slept.
    good_since: Option<Instant>,
    good_at: Option<Instant>,
    looked_at: Option<Instant>,
    /// The phase the page was told last.
    told_phase: &'static str,
    watching: Vec<String>,
    ringing: Option<Ringing>,
    withdraw: Option<Ringing>,
    private: Option<ActivePrivate>,
}

impl<E: CallEngine> CallController<E> {
    pub fn new(engine: E, self_user: String) -> Self {
        Self {
            engine,
            self_user,
            server_id: None,
            channel: None,
            joining: None,
            fluxer_guild: None,
            fluxer_channel: None,
            request: 1,
            attempt: None,
            session_id: None,
            video_request: None,
            // Video tickets use their own range so they never meet a voice request id.
            next_request: 1 << 40,
            muted: false,
            deafened: false,
            screen: None,
            camera: None,
            video_capable: false,
            paused: None,
            rejoin: None,
            silent_since: None,
            good_since: None,
            good_at: None,
            looked_at: None,
            told_phase: "idle",
            watching: Vec::new(),
            ringing: None,
            withdraw: None,
            private: None,
        }
    }

    pub fn server_id(&self) -> Option<&str> {
        self.server_id.as_deref()
    }
    pub fn channel(&self) -> Option<&str> {
        self.channel.as_deref()
    }
    pub fn joining(&self) -> Option<&str> {
        self.joining.as_deref()
    }
    pub fn muted(&self) -> bool {
        self.muted
    }
    pub fn deafened(&self) -> bool {
        self.deafened
    }
    pub fn watching(&self) -> &[String] {
        &self.watching
    }
    pub fn video_request_id(&self) -> Option<u64> {
        self.video_request.map(|(id, _)| id)
    }
    pub fn paused(&self) -> bool {
        self.paused.is_some()
    }
    /// The peer of a private call being set up, for the ring route.
    pub fn ringing_peer(&self) -> Option<(&str, &str)> {
        self.ringing
            .as_ref()
            .map(|ringing| (ringing.server_id.as_str(), ringing.peer.as_str()))
    }

    /// We placed a private call and it is not answered yet.
    pub fn calling(&self) -> bool {
        self.ringing.as_ref().is_some_and(|ringing| ringing.ours)
    }

    /// In a call, also while it is being joined again.
    fn seated(&self) -> bool {
        self.channel.is_some() || self.rejoin.is_some()
    }

    /// Our place in the call on `server_id`, for the voice states.
    pub fn own_seat(&self, server_id: &str) -> Option<states::OwnSeat> {
        let channel_id = match &self.rejoin {
            Some(_) => self.channel.as_ref().or(self.joining.as_ref()),
            None => self.channel.as_ref(),
        };
        let state = self.state_out();
        Some(states::OwnSeat {
            channel_id: channel_id
                .filter(|_| self.server_id.as_deref() == Some(server_id))?
                .clone(),
            session_id: self.session_id?,
            muted: state.muted,
            deafened: state.deafened,
            sharing: state.sharing,
            camera: state.camera,
        })
    }

    fn state_out(&self) -> VoiceStateOut {
        VoiceStateOut {
            muted: self.muted,
            deafened: self.deafened,
            sharing: self.screen.is_some(),
            camera: self.camera.is_some(),
        }
    }

    fn self_state(&self, joined: bool) -> Out {
        Out::Gateway(Dispatch {
            event: "VOICE_STATE_UPDATE",
            data: json!({
                "guild_id": self.fluxer_guild,
                "channel_id": if joined { json!(self.fluxer_channel) } else { Value::Null },
                "user_id": self.self_user,
                "connection_id": self.session_id.map(states::connection_id),
                "session_id": self.session_id.map(|id| id.to_string()),
                "mute": false,
                "deaf": false,
                "self_mute": self.muted,
                "self_deaf": self.deafened,
                "self_video": joined && self.camera.is_some(),
                "self_stream": joined && self.screen.is_some(),
                "suppress": false,
                "e2ee_capable": true,
                "p2p": false,
            }),
        })
    }

    fn voice_server_update(&self) -> Option<Out> {
        let session_id = self.session_id?;
        Some(Out::Gateway(Dispatch {
            event: "VOICE_SERVER_UPDATE",
            data: json!({
                "relay": true,
                "token": "relay",
                "endpoint": "wss://relay.invalid",
                "connection_id": states::connection_id(session_id),
                "guild_id": self.fluxer_guild,
                "channel_id": self.fluxer_channel,
            }),
        }))
    }

    fn phase(&self) -> &'static str {
        if self.ringing.is_some() {
            "ringing"
        } else if self.rejoin.is_some() {
            "paused"
        } else if self.joining.is_some() {
            "joining"
        } else if self.paused.is_some() {
            "paused"
        } else if self.channel.is_some() && self.engine.connected() {
            "connected"
        } else if self.channel.is_some() {
            "connecting"
        } else {
            "idle"
        }
    }

    /// The `call` host event with the whole state; the page keeps the last one.
    pub fn host_state(&mut self) -> Out {
        self.told_phase = self.phase();
        Out::Host(HostEvent::call(json!({
            "type": "state",
            "phase": self.told_phase,
            "muted": self.muted,
            "deafened": self.deafened,
            "camera": self.camera.is_some(),
            "sharing": self.screen.is_some(),
            "paused": self.paused.as_deref().or(self.rejoin.as_ref().map(|_| REJOINING)),
        })))
    }

    fn error(text: impl Into<String>) -> Out {
        Out::Host(HostEvent::call(
            json!({"type": "error", "message": text.into()}),
        ))
    }

    /// egui `stop_media`: everything stops; an answer still on its way is ignored.
    fn stop_media(&mut self) {
        self.request = self.request.wrapping_add(1);
        self.attempt = None;
        self.video_request = None;
        self.joining = None;
        self.channel = None;
        self.server_id = None;
        self.session_id = None;
        self.screen = None;
        self.camera = None;
        self.video_capable = false;
        self.rejoin = None;
        self.silent_since = None;
        self.good_since = None;
        self.good_at = None;
        self.paused = None;
        self.watching.clear();
        self.engine.stop();
    }

    /// Nobody waits for this private call any more, so it must not ring on.
    fn stop_ringing(&mut self, out: &mut Vec<Out>) {
        let Some(ringing) = self.ringing.take() else {
            return;
        };
        if let Some(call_id) = ringing.call_id {
            // The caller withdraws; the person called says no.
            let action = if ringing.ours { "cancel" } else { "decline" };
            out.push(Out::Net(NetOut::PrivateCall {
                server_id: ringing.server_id,
                call_id: Some(call_id),
                body: json!({"action": action}),
            }));
        } else if ringing.ours {
            // The server has not answered the start yet: cancel when it does.
            self.withdraw = Some(ringing);
        }
    }

    /// Stop, end a private call, tell the server and the page.
    fn leave(&mut self, out: &mut Vec<Out>) {
        let connected = self.channel.is_some() && self.engine.connected();
        let was_in_room = self.channel.is_some() || self.joining.is_some();
        self.stop_ringing(out);
        if let Some(active) = self.private.take() {
            out.push(Out::Net(NetOut::PrivateCall {
                server_id: active.server_id,
                call_id: Some(active.call_id),
                body: json!({"action": "end"}),
            }));
        }
        // Before the media stops: it still names the seat the page has to clear.
        let left = self.self_state(false);
        self.stop_media();
        if connected {
            self.engine.play(Cue::CallEnd);
        }
        if was_in_room {
            out.push(Out::Net(NetOut::Leave));
        }
        out.push(left);
        out.push(self.host_state());
    }

    fn mute_deafen(&mut self, muted: bool, deafened: bool, out: &mut Vec<Out>) -> bool {
        let mut changed = false;
        if muted != self.muted {
            self.muted = muted;
            self.engine.set_muted(muted);
            self.engine
                .play(if muted { Cue::Mute } else { Cue::Unmute });
            changed = true;
        }
        if deafened != self.deafened {
            self.deafened = deafened;
            self.engine.set_deafened(deafened);
            self.engine
                .play(if deafened { Cue::Deafen } else { Cue::Undeafen });
            changed = true;
        }
        if changed && self.channel.is_some() {
            out.push(Out::Net(NetOut::State(self.state_out())));
        }
        changed
    }

    fn begin_join(&mut self, server_id: String, channel_id: String, op: &Op4, out: &mut Vec<Out>) {
        // Choosing another room ends the current call first (egui join_voice).
        let connected = self.channel.is_some() && self.engine.connected();
        let was_in_room = self.channel.is_some();
        if let Some(active) = self.private.take() {
            out.push(Out::Net(NetOut::PrivateCall {
                server_id: active.server_id,
                call_id: Some(active.call_id),
                body: json!({"action": "end"}),
            }));
        }
        self.stop_media();
        if connected {
            self.engine.play(Cue::Moved);
        }
        if was_in_room {
            out.push(Out::Net(NetOut::Leave));
        }
        self.muted = op.self_mute;
        self.deafened = op.self_deaf;
        self.fluxer_guild = op.guild_id.clone();
        self.fluxer_channel = op.channel_id.clone();
        self.server_id = Some(server_id.clone());
        self.joining = Some(channel_id.clone());
        out.push(Out::Net(NetOut::Join {
            server_id,
            channel_id,
            request_id: self.request,
        }));
        out.push(self.host_state());
    }

    /// Client op 4.
    pub fn on_op4(&mut self, op: Op4, target: Target) -> Vec<Out> {
        let mut out = Vec::new();
        if let Some(keys) = &op.viewer_stream_keys {
            if *keys != self.watching {
                self.watching = keys.clone();
                out.push(Out::Host(HostEvent::call(
                    json!({"type": "watch", "streams": keys}),
                )));
            }
        }
        match target {
            Target::Unknown => {
                out.push(Self::error("This voice room is not available."));
                out.push(self.self_state(false));
            }
            Target::Leave => {
                if self.channel.is_none() && self.joining.is_none() && self.ringing.is_none() {
                    if op.connection_id.is_some() {
                        // A stale server-side voice seat (for example after a
                        // timeout or reconnect): ask the server to clear it
                        // without flipping local mute/deafen.
                        out.push(Out::Net(NetOut::Leave));
                    } else if self.mute_deafen(op.self_mute, op.self_deaf, &mut out) {
                        // Mute and deafen also work outside a call, as in Fluxer.
                        out.push(self.host_state());
                    }
                } else {
                    self.leave(&mut out);
                }
            }
            Target::Room {
                server_id,
                channel_id,
                refusal,
            } => {
                if !should_join(
                    self.channel.as_deref(),
                    self.joining.as_deref(),
                    &channel_id,
                ) {
                    let changed = self.mute_deafen(op.self_mute, op.self_deaf, &mut out);
                    let joined = self.seated();
                    let needs_attach = joined && op.connection_id.is_none();
                    if needs_attach {
                        self.fluxer_guild = op.guild_id.clone();
                        self.fluxer_channel = op.channel_id.clone();
                    }
                    if changed || needs_attach {
                        out.push(self.self_state(joined));
                        if needs_attach {
                            if let Some(server_update) = self.voice_server_update() {
                                out.push(server_update);
                            }
                        }
                        out.push(self.host_state());
                    }
                    return out;
                }
                if let Some(reason) = refusal {
                    out.push(Self::error(reason));
                    out.push(self.self_state(false));
                    return out;
                }
                self.stop_ringing(&mut out);
                self.begin_join(server_id, channel_id, &op, &mut out);
            }
            Target::Peer {
                server_id,
                peer,
                own_user_id,
                call,
            } => {
                let same = self
                    .ringing
                    .as_ref()
                    .is_some_and(|ringing| ringing.server_id == server_id && ringing.peer == peer);
                let in_same_call = call
                    .as_ref()
                    .is_some_and(|call| self.channel.as_deref() == Some(&call.channel_id));
                if same
                    || in_same_call
                    || call
                        .as_ref()
                        .is_some_and(|call| self.joining.as_deref() == Some(&call.channel_id))
                {
                    let changed = self.mute_deafen(op.self_mute, op.self_deaf, &mut out);
                    let needs_attach = in_same_call && op.connection_id.is_none();
                    if needs_attach {
                        self.fluxer_guild = None;
                        self.fluxer_channel = op.channel_id.clone();
                    }
                    if changed || needs_attach {
                        if needs_attach {
                            out.push(self.self_state(true));
                            if let Some(server_update) = self.voice_server_update() {
                                out.push(server_update);
                            }
                        }
                        out.push(self.host_state());
                    }
                    return out;
                }
                self.muted = op.self_mute;
                self.deafened = op.self_deaf;
                match call {
                    Some(call) if call.state == "accepted" => {
                        self.ringing = None;
                        self.private = None;
                        self.begin_join(server_id.clone(), call.channel_id.clone(), &op, &mut out);
                        self.private = Some(ActivePrivate {
                            server_id,
                            call_id: call.id,
                        });
                    }
                    Some(call) if call.recipient_id == own_user_id => {
                        // Answering: accept, then join when the server lists it as accepted.
                        out.push(Out::Net(NetOut::PrivateCall {
                            server_id: server_id.clone(),
                            call_id: Some(call.id.clone()),
                            body: json!({"action": "accept"}),
                        }));
                        self.start_ringing(
                            server_id,
                            peer,
                            own_user_id,
                            Some(call.id),
                            false,
                            &op,
                            &mut out,
                        );
                        out.push(self.host_state());
                    }
                    Some(call) => {
                        // Our own call is still ringing: wait for the answer.
                        self.start_ringing(
                            server_id,
                            peer,
                            own_user_id,
                            Some(call.id),
                            true,
                            &op,
                            &mut out,
                        );
                        out.push(self.host_state());
                    }
                    None => {
                        out.push(Out::Net(NetOut::PrivateCall {
                            server_id: server_id.clone(),
                            call_id: None,
                            body: json!({"peer_id": peer}),
                        }));
                        self.start_ringing(server_id, peer, own_user_id, None, true, &op, &mut out);
                        out.push(self.host_state());
                    }
                }
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn start_ringing(
        &mut self,
        server_id: String,
        peer: String,
        own_user_id: String,
        call_id: Option<String>,
        ours: bool,
        op: &Op4,
        out: &mut Vec<Out>,
    ) {
        if self.channel.is_some() || self.joining.is_some() {
            self.leave(out);
            // The page would take "idle" for the end of the call that begins now.
            out.pop_if(|last| matches!(last, Out::Host(_)));
        }
        self.withdraw = None;
        self.stop_ringing(out);
        self.fluxer_guild = None;
        self.fluxer_channel = op.channel_id.clone();
        self.ringing = Some(Ringing {
            server_id,
            peer,
            own_user_id,
            call_id,
            ours,
        });
    }

    /// A private call answer from the server (`/api/private-calls` reply).
    pub fn on_private_call_reply(&mut self, call: &PrivateCall) -> Vec<Out> {
        if let Some(withdraw) = self.withdraw.take() {
            if super::peer(call, &withdraw.own_user_id) == withdraw.peer && call.state == "ringing"
            {
                return vec![Out::Net(NetOut::PrivateCall {
                    server_id: withdraw.server_id,
                    call_id: Some(call.id.clone()),
                    body: json!({"action": "cancel"}),
                })];
            }
            self.withdraw = Some(withdraw);
        }
        let Some(ringing) = &mut self.ringing else {
            return Vec::new();
        };
        if super::peer(call, &ringing.own_user_id) == ringing.peer {
            ringing.call_id = Some(call.id.clone());
        }
        self.on_calls(std::slice::from_ref(call), u64::MAX)
            .into_iter()
            .collect()
    }

    /// Each bootstrap's private call list: join a call once it is accepted,
    /// give up when it was declined, cancelled or expired.
    /// `now_unix = u64::MAX` means "do not judge expiry" (a single reply).
    pub fn on_calls(&mut self, calls: &[PrivateCall], now_unix: u64) -> Vec<Out> {
        let mut out = Vec::new();
        let Some(ringing) = self.ringing.clone() else {
            // The other person hung up: the call is over, not lost.
            let over = self.private.as_ref().is_some_and(|active| {
                calls.iter().any(|call| {
                    call.id == active.call_id
                        && !matches!(call.state.as_str(), "ringing" | "accepted")
                })
            });
            if over {
                self.private = None;
                self.leave(&mut out);
            }
            return out;
        };
        let call = calls.iter().find(|call| match &ringing.call_id {
            Some(id) => call.id == *id,
            None => {
                super::peer(call, &ringing.own_user_id) == ringing.peer
                    && matches!(call.state.as_str(), "ringing" | "accepted")
            }
        });
        match call {
            Some(call)
                if call.state == "accepted"
                    && (now_unix == u64::MAX || call.expires_at > now_unix) =>
            {
                self.ringing = None;
                let op = Op4 {
                    guild_id: None,
                    channel_id: self.fluxer_channel.clone(),
                    connection_id: None,
                    self_mute: self.muted,
                    self_deaf: self.deafened,
                    viewer_stream_keys: None,
                };
                self.begin_join(
                    ringing.server_id.clone(),
                    call.channel_id.clone(),
                    &op,
                    &mut out,
                );
                self.private = Some(ActivePrivate {
                    server_id: ringing.server_id,
                    call_id: call.id.clone(),
                });
            }
            Some(call)
                if call.state == "ringing"
                    && (now_unix == u64::MAX || call.expires_at > now_unix) =>
            {
                if let Some(ringing) = &mut self.ringing {
                    ringing.call_id = Some(call.id.clone());
                }
            }
            Some(_) => {
                self.ringing = None;
                out.push(Self::error("The call was not answered."));
                out.push(self.self_state(false));
                out.push(self.host_state());
            }
            None if now_unix != u64::MAX && ringing.call_id.is_some() => {
                self.ringing = None;
                out.push(Self::error("The call ended before it was answered."));
                out.push(self.self_state(false));
                out.push(self.host_state());
            }
            None => {}
        }
        out
    }

    /// `Update::VoiceJoined`. `video_capable` = the server lists `native-rtc-v1`.
    pub fn on_joined(
        &mut self,
        channel_id: &str,
        request_id: u64,
        session_id: u64,
        joined: E::Joined,
        video_capable: bool,
    ) -> Vec<Out> {
        let mut out = Vec::new();
        if !accepts_join(
            self.joining.as_deref(),
            self.request,
            channel_id,
            request_id,
        ) {
            return out;
        }
        self.joining = None;
        self.attempt = Some(request_id);
        self.channel = Some(channel_id.to_owned());
        // The page keeps its first connection (`states::OwnSeat`).
        let again = self.rejoin.is_some() && self.session_id.is_some();
        if !again {
            self.session_id = Some(session_id);
        }
        // The seat comes with keys, so a wait for them while joining is over.
        self.paused = None;
        self.silent_since = None;
        self.video_capable = video_capable;
        self.engine.set_muted(self.muted);
        self.engine.set_deafened(self.deafened);
        match self.engine.start_voice(joined) {
            Ok(()) => {
                out.push(self.self_state(true));
                if let Some(server_update) = self.voice_server_update().filter(|_| !again) {
                    out.push(server_update);
                }
                out.push(Out::Net(NetOut::State(self.state_out())));
                if video_capable {
                    out.extend(self.request_video());
                }
                out.push(self.host_state());
            }
            Err(error) => {
                self.leave(&mut out);
                out.insert(0, Self::error(error));
            }
        }
        out
    }

    fn request_video(&mut self) -> Option<Out> {
        let channel = self.channel.clone()?;
        if self.video_request.is_some() || self.paused.is_some() {
            return None;
        }
        let request_id = self.next_request;
        self.next_request += 1;
        self.video_request = Some((request_id, self.request));
        Some(Out::Net(NetOut::VideoTicket {
            channel_id: channel,
            request_id,
        }))
    }

    /// `Update::RtcToken`.
    pub fn on_video_ticket(&mut self, request_id: u64, video: E::Video) -> Vec<Out> {
        if self.video_request != Some((request_id, self.request)) || self.channel.is_none() {
            return Vec::new();
        }
        self.video_request = None;
        match self.engine.start_video(video) {
            Ok(()) => Vec::new(),
            Err(error) => vec![Self::error(error)],
        }
    }

    /// `Update::RequestFailed` for an in-flight `Command::RtcToken`.
    pub fn on_video_failed(&mut self, request_id: u64) -> bool {
        if self.video_request != Some((request_id, self.request)) || self.channel.is_none() {
            return false;
        }
        self.video_request = None;
        true
    }

    /// Ask the server for a fresh video ticket while still in the voice room
    /// (for example after a ticket failure or an SFU/tunnel disconnect).
    pub fn reconnect_video(&mut self, video_capable: bool) -> Vec<Out> {
        self.video_capable = video_capable;
        if !video_capable || self.channel.is_none() || self.paused.is_some() {
            return Vec::new();
        }
        self.request_video().into_iter().collect()
    }

    /// `Update::VoiceJoinFailed`: only for the attempt still waiting.
    pub fn on_join_failed(
        &mut self,
        channel_id: &str,
        request_id: u64,
        error: String,
        now: Instant,
    ) -> Vec<Out> {
        if self.joining.as_deref() != Some(channel_id) || request_id != self.request {
            return Vec::new();
        }
        if self.rejoin.is_some() {
            return self.join_again(now, error);
        }
        let mut out = vec![Self::error(error)];
        self.private = None;
        let left = self.self_state(false);
        self.stop_media();
        out.push(left);
        out.push(self.host_state());
        out
    }

    /// `Update::VoiceCallFailed`: a running call ended by the server.
    pub fn on_call_failed(
        &mut self,
        channel_id: &str,
        request_id: u64,
        error: String,
        ending: Ending,
        now: Instant,
    ) -> Vec<Out> {
        if !accepts_call_failure(
            self.channel.as_deref(),
            self.attempt,
            self.joining.is_some(),
            channel_id,
            request_id,
        ) {
            return Vec::new();
        }
        if ending == Ending::Lost {
            return self.join_again(now, error);
        }
        // A private call ends when the other person hangs up. That is no fault.
        let mut out = match self.private {
            Some(_) => Vec::new(),
            None => vec![Self::error(error)],
        };
        self.leave(&mut out);
        out.retain(|item| !matches!(item, Out::Net(NetOut::Leave)));
        out
    }

    /// The connection is gone and could not be repaired in place: stop the
    /// media and join the same room again in a moment. The page stays in the
    /// call, and mute, camera and screen are kept.
    fn join_again(&mut self, now: Instant, error: String) -> Vec<Out> {
        let Some(room) = self.channel.take().or(self.joining.take()) else {
            return Vec::new();
        };
        let (since, attempts) = match &self.rejoin {
            Some(rejoin) => (rejoin.since, rejoin.attempts + 1),
            None => (self.good_at.unwrap_or(now), 0),
        };
        if now.saturating_duration_since(since) >= REJOIN_WINDOW {
            self.channel = Some(room);
            let mut out = vec![Self::error(error)];
            self.leave(&mut out);
            return out;
        }
        self.engine.stop();
        self.request = self.request.wrapping_add(1);
        self.attempt = None;
        self.video_request = None;
        self.video_lost();
        self.paused = None;
        self.silent_since = None;
        self.joining = Some(room);
        let wait = [1, 2, 4, 8].get(attempts as usize).copied().unwrap_or(15);
        self.rejoin = Some(Rejoin {
            since,
            attempts,
            next: Some(now + Duration::from_secs(wait)),
            sent: now,
        });
        vec![self.host_state()]
    }

    /// Watch the connection. Call it often.
    pub fn watch_connection(&mut self, now: Instant) -> Vec<Out> {
        let steady = self
            .looked_at
            .replace(now)
            .is_some_and(|last| now.saturating_duration_since(last) < Duration::from_secs(5));
        if !steady || !self.engine.connected() {
            self.good_since = None;
        } else if now.saturating_duration_since(*self.good_since.get_or_insert(now))
            >= Duration::from_secs(10)
        {
            self.good_at = Some(now);
        }
        if self.channel.is_some() && self.paused.is_none() {
            if self.engine.connected() {
                self.silent_since = None;
                // Voice starts before its connection is up, so the page was
                // told "connecting" and has to hear when that is over.
                if self.rejoin.take().is_some() || self.told_phase != self.phase() {
                    return vec![self.host_state()];
                }
                return Vec::new();
            }
            let since = *self.silent_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= SOUND_LOST_AFTER {
                return self.join_again(
                    now,
                    "The call could not reconnect. Check the connection and join again.".into(),
                );
            }
            // Until then the page must not go on saying that the call is fine.
            if now.saturating_duration_since(since) >= SOUND_GONE_AFTER
                && self.told_phase != self.phase()
            {
                return vec![self.host_state()];
            }
            return Vec::new();
        }
        self.silent_since = None;
        let Some(rejoin) = self.rejoin.as_mut().filter(|_| self.channel.is_none()) else {
            return Vec::new();
        };
        let due = match rejoin.next {
            None if now.saturating_duration_since(rejoin.sent) >= JOIN_ANSWER => {
                return self.join_again(now, "The server did not answer.".into());
            }
            None => false,
            Some(at) => at <= now,
        };
        if due {
            rejoin.next = None;
            rejoin.sent = now;
        }
        match (due, &self.server_id, &self.joining) {
            (true, Some(server_id), Some(channel_id)) => vec![Out::Net(NetOut::Join {
                server_id: server_id.clone(),
                channel_id: channel_id.clone(),
                request_id: self.request,
            })],
            _ => Vec::new(),
        }
    }

    /// `Update::VoiceLeft`.
    pub fn on_left(&mut self) -> Vec<Out> {
        if self.joining.is_some() || self.channel.is_none() {
            return Vec::new();
        }
        let mut out = Vec::new();
        self.leave(&mut out);
        out.retain(|item| !matches!(item, Out::Net(NetOut::Leave)));
        out
    }

    /// `Update::VoiceEncryptionPaused`: media stops, the room stays chosen,
    /// Relay's reason is shown.
    pub fn on_encryption_paused(&mut self, channel_id: &str, error: String) -> Vec<Out> {
        if self.channel.as_deref() != Some(channel_id)
            && self.joining.as_deref() != Some(channel_id)
        {
            return Vec::new();
        }
        self.engine.stop();
        self.video_request = None;
        self.video_lost();
        self.paused = Some(error.clone());
        // A call that begins often waits a moment for its first keys. Only what
        // the person must do something about is an error then.
        let passes = self.joining.is_some() && error.contains("automatic");
        let mut out = Vec::new();
        if !passes {
            out.push(Self::error(error));
        }
        out.push(self.host_state());
        out
    }

    /// `Update::VoiceEncryptionChanged`: new call keys, voice restarts in place.
    pub fn on_encryption_changed(
        &mut self,
        channel_id: &str,
        joined: E::Joined,
        video_capable: bool,
    ) -> Vec<Out> {
        if self.channel.as_deref() != Some(channel_id) {
            return Vec::new();
        }
        self.engine.stop();
        self.video_request = None;
        self.video_lost();
        self.video_capable = video_capable;
        self.paused = None;
        self.engine.set_muted(self.muted);
        self.engine.set_deafened(self.deafened);
        let mut out = Vec::new();
        match self.engine.start_voice(joined) {
            Ok(()) => {
                out.push(Out::Net(NetOut::State(self.state_out())));
                if video_capable {
                    out.extend(self.request_video());
                }
            }
            Err(error) => out.push(Self::error(error)),
        }
        out.push(self.host_state());
        out
    }

    /// `Update::VoiceKeysRotated`: someone joined or left, and the running
    /// call takes the new keys without stopping anything.
    pub fn on_keys_rotated(&mut self, channel_id: &str, keys: E::Keys, immediate: bool) -> Vec<Out> {
        if self.channel.as_deref() != Some(channel_id) || self.engine.rotate_keys(keys, immediate) {
            return Vec::new();
        }
        self.restart_media(channel_id)
    }

    /// `Update::VoiceKeysHeld`: someone left; nothing is sent or played for the
    /// moment it takes to agree on keys they do not have.
    pub fn on_keys_held(&mut self, channel_id: &str) -> Vec<Out> {
        if self.channel.as_deref() != Some(channel_id) || self.engine.hold_keys() {
            return Vec::new();
        }
        self.restart_media(channel_id)
    }

    fn restart_media(&self, channel_id: &str) -> Vec<Out> {
        vec![Out::Net(NetOut::RestartMedia {
            channel_id: channel_id.to_owned(),
        })]
    }

    fn share(&mut self, camera: bool) -> &mut Option<Share> {
        if camera {
            &mut self.camera
        } else {
            &mut self.screen
        }
    }

    fn start_source(&mut self, camera: bool, request: &ShareRequest) -> Result<(), String> {
        if camera {
            self.engine.start_camera(request)
        } else {
            self.engine.start_screen(request)
        }
    }

    fn source_state(&mut self) -> Vec<Out> {
        vec![
            Out::Net(NetOut::State(self.state_out())),
            self.self_state(self.seated()),
            self.host_state(),
        ]
    }

    /// `call.startCamera`, `call.startScreen` and the stops.
    pub fn set_source(&mut self, camera: bool, request: Option<&ShareRequest>) -> Vec<Out> {
        let Some(request) = request else {
            if !self.seated() {
                return Vec::new();
            }
            if camera {
                self.engine.stop_camera();
            } else {
                self.engine.stop_screen();
            }
            *self.share(camera) = None;
            return self.source_state();
        };
        if self.channel.is_none() || self.paused.is_some() {
            return vec![Self::error("Join a voice room before sharing.")];
        }
        // While video is still connecting the share waits for it; without
        // video on this server the engine says why it cannot start.
        let running = self.engine.video_ready() || !self.video_capable;
        if running {
            if let Err(error) = self.start_source(camera, request) {
                return vec![Self::error(error)];
            }
        }
        *self.share(camera) = Some(Share {
            request: request.clone(),
            running,
            was_live: running,
            waiting_since: None,
            resumes: VecDeque::new(),
        });
        self.source_state()
    }

    /// The video connection is gone, and every capture with it. The shares are
    /// kept; `resume_sources` starts them again.
    pub fn video_lost(&mut self) {
        for share in [&mut self.camera, &mut self.screen].into_iter().flatten() {
            share.running = false;
        }
    }

    /// Start waiting cameras and screens once video is up. Call it often.
    /// `reason` is why video is not up, when that is known.
    pub fn resume_sources(&mut self, now: Instant, reason: Option<&str>) -> Vec<Out> {
        let mut out = Vec::new();
        for camera in [true, false] {
            let ready = self.paused.is_none() && self.engine.video_ready();
            let Some(share) = self.share(camera).as_mut().filter(|share| !share.running) else {
                continue;
            };
            let since = *share.waiting_since.get_or_insert(now);
            let limit = if share.was_live { RESUME_WAIT } else { FIRST_START_WAIT };
            while share
                .resumes
                .front()
                .is_some_and(|at| now.saturating_duration_since(*at) >= RESUME_WINDOW)
            {
                share.resumes.pop_front();
            }
            let failure = if share.resumes.len() >= MAX_RESUMES {
                Some("the video connection keeps dropping".to_owned())
            } else if ready {
                share.resumes.push_back(now);
                share.waiting_since = None;
                share.running = true;
                share.was_live = true;
                let request = share.request.clone();
                self.start_source(camera, &request).err()
            } else if now.saturating_duration_since(since) >= limit {
                Some(reason.unwrap_or("there is no video connection").to_owned())
            } else {
                None
            };
            if let Some(failure) = failure {
                *self.share(camera) = None;
                let what = if camera { "camera" } else { "screen share" };
                out.push(Self::error(format!("Your {what} stopped: {failure}")));
                out.extend(self.source_state());
            }
        }
        out
    }

    /// The engine found a capture stopped by itself (window closed, camera unplugged).
    pub fn source_ended(&mut self, camera: bool) -> Vec<Out> {
        let share = self.share(camera);
        if !share.as_ref().is_some_and(|share| share.running) {
            return Vec::new();
        }
        *share = None;
        self.source_state()
    }

    /// The media port's `setMicrophoneEnabled` / `publishMicrophone`. Fluxer
    /// sends every mute and deafen change as op 4 as well, and its media calls
    /// run on their own async path, so after quick clicks an old "microphone
    /// off" could land after a newer op 4, mute us again and flip the button
    /// back to red. Op 4 alone decides mute and deafen; this only answers.
    pub fn set_microphone_enabled(&mut self, _enabled: bool) -> Vec<Out> {
        Vec::new()
    }

    pub fn set_user_volume(&mut self, user_id: &str, volume: f32) {
        let volume = if volume.is_finite() {
            volume.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.engine.set_user_volume(user_id, volume);
    }
}

/// Speaking users as the page wants them (Fluxer snowflakes), only on change.
#[derive(Default)]
pub struct SpeakingTracker {
    last: Vec<String>,
}

impl SpeakingTracker {
    pub fn update(&mut self, mut users: Vec<String>) -> Option<HostEvent> {
        users.sort();
        users.dedup();
        if users == self.last {
            return None;
        }
        self.last = users.clone();
        Some(HostEvent::call(json!({"type": "speaking", "users": users})))
    }
}
