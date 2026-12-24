// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/MediaEngineFacade.ts

// Relay's engine stops camera and screen with the call, so nothing has to be waited for when a call ends:
// ending one and starting the next follow each other directly.
// Left out: restoring a call after the page was loaded again (the server's voice state brings it back).

use super::connection::{connection, DisconnectReason, Place};
use super::gateway_error::{select_gateway_error_decision, GatewayErrorTold};
use super::gateway_writes::gateway_writes;
use super::local_audio::{forget_microphone, is_push_to_talk_active, reconcile_local_audio_state, sync_local_voice_state_with_server, VoiceStatePartial};
use super::own_media::reset_local_media_state;
use super::stream_keys::get_stream_key;
use super::stream_watch::stream_watch;
use super::voice_channel_connector::{is_channel_limit_allowed, send_voice_state_connect, send_voice_state_disconnect};
use super::voice_participant_identity::build_voice_participant_identity;
use super::voice_self_join_chime::play_self_join_chime_once;
use crate::alerts::voice_channel_full_modal::show_voice_channel_full_modal;
use crate::relay::call_state::{relay_call_state, RelayCallPhase};
use crate::relay::first_join::relay_before_first_join;
use crate::relay::participants::participants;
use crate::state::call_media_prefs::call_media_prefs;
use crate::state::voice_call_layout::{voice_call_layout, PinnedSource};
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::channel_constants::channel_types;
use base::{tr, Id, Str};
use host::gateway::event::VoiceServer;
use host::log::Logger;
use host::timers::Timer;
use rx::{batch, untracked};
use ::state::voice::voice_session_restore::voice_session_restore;
use ::state::voice::local_voice_state::LocalVoiceStateSeed;
use ::state::navigation::navigation_commands::select_channel;
use ::state::navigation::navigation::NavigationMode;
use ::state::notification::sound_commands::{play_sound};
use ::state::notification::sound_utils::SoundType;
use ::state::slots::{AccountGateFlow, ACCOUNT_GATE_FLOW};
use ::state::presence::idle::idle;
use ::state::user::account_gates::can_perform;
use ::state::{channels, guild_mature_content_agree, guild_members, guilds, input_keybind, local_voice_state, users, voice_states, Channel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui::commands::toast_commands;
use view::{web, Listen, Listener};
use ui::dialogs::alerts::show_generic_error_modal;

const LOGGER: Logger = Logger::new("MediaEngine");
const DEFERRED_DISCONNECT_TIMEOUT_MS: u32 = 5000;
const AFK_CHECK_INTERVAL_MS: u32 = 10_000;

#[derive(Default)]
pub struct MediaEngine {
    pending_user_move: Cell<Option<Place>>,
    pending_server_disconnect: RefCell<Option<(Str, Timer)>>,
    afk: RefCell<Option<Timer>>,
    terminal_unload_sent: Cell<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct ConnectOptions {
    pub skip_channel_gate: bool,
    pub defer_navigation_until_connected: bool,
    pub initial_viewer_stream_keys: Vec<Str>,
}

rx::store!(pub fn media_engine() -> MediaEngine = MediaEngine::default(););

fn show_voice_error_modal(message: Str) {
    show_generic_error_modal(Some(tr!("Something went wrong").into()), message);
}

fn voice_gate_action(channel: Option<&Channel>) -> &'static str {
    match channel.map(|channel| channel.kind) {
        Some(channel_types::DM) => tier_gated_actions::CALL,
        Some(channel_types::GROUP_DM) => tier_gated_actions::GROUP_CALL,
        _ => tier_gated_actions::VOICE,
    }
}

fn navigate_to_voice_channel(place: Place) {
    if untracked(|| channels().get_channel(place.channel)).is_some() {
        select_channel(place.guild, Some(place.channel), None, NavigationMode::Push);
    }
}

impl MediaEngine {
    fn resolve_voice_connect_channel(&self, guild: Option<Id>, channel: Id) -> Option<Rc<Channel>> {
        let channel = untracked(|| channels().get_channel(channel))?;
        let fits = match channel.kind {
            channel_types::GUILD_VOICE => guild.is_none() || channel.guild_id == guild,
            channel_types::DM | channel_types::GROUP_DM => guild.is_none(),
            _ => false,
        };
        fits.then_some(channel)
    }

    pub fn connect_to_voice_channel(&'static self, guild: Option<Id>, channel_id: Id, options: ConnectOptions) {
        let guild = guild.filter(|guild| *guild != Id::ME);
        self.terminal_unload_sent.set(false);
        voice_call_layout().reset();
        let Some(channel) = self.resolve_voice_connect_channel(guild, channel_id) else {
            self.clear_unavailable_voice_target(channel_id, true);
            return;
        };
        let guild = guild.or(channel.guild_id);
        let me = untracked(|| users().current_user_id());
        let timed_out = untracked(|| Some(guild_members().get_member(guild?, me?)?.is_timed_out())).unwrap_or(false);
        if timed_out {
            show_voice_error_modal(tr!("You can't join while you're timed out.").into());
            return;
        }
        let gate = untracked(|| {
            let is_owner = guild.and_then(|guild| guilds().get_guild(guild)).is_some_and(|guild| guild.is_owner(me));
            can_perform(users().get_current_user().as_deref(), voice_gate_action(Some(&channel)), is_owner)
        });
        if !gate.allowed {
            if let Some(need) = gate.need {
                ACCOUNT_GATE_FLOW.call(AccountGateFlow { action: gate.action.into(), need, retry: None });
            }
            return;
        }
        if !host::gateway::connection().is_connected() {
            LOGGER.warn("not connected to the server");
            return;
        }
        if !options.skip_channel_gate && untracked(|| guild_mature_content_agree().should_show_gate(Some(channel_id), guild)) {
            select_channel(guild, Some(channel_id), None, NavigationMode::Push);
            return;
        }
        if !is_channel_limit_allowed(guild, channel_id) {
            show_voice_channel_full_modal();
            return;
        }
        relay_call_state().start();
        participants().start();
        let in_call = untracked(|| connection().connected());
        relay_before_first_join(in_call, move || self.connect_directly(Place { guild, channel: channel_id }, &options));
    }

    fn connect_directly(&'static self, place: Place, options: &ConnectOptions) {
        voice_call_layout().reset();
        let now = untracked(|| connection().state());
        if now.connected || now.connecting {
            if now.place() == Some(place) {
                return;
            }
            self.pending_user_move.set(Some(place));
            self.disconnect_for_channel_move(false);
        }
        if !connection().start_connection(place) {
            return;
        }
        stream_watch().replace(&options.initial_viewer_stream_keys, false);
        if !options.defer_navigation_until_connected {
            navigate_to_voice_channel(place);
        }
        send_voice_state_connect(place.guild, place.channel, untracked(|| stream_watch().keys()));
    }

    pub fn retry_failed_voice_connection(&'static self) {
        let Some(target) = untracked(|| connection().state()).failed else { return };
        connection().reset();
        self.connect_to_voice_channel(target.guild, target.channel, ConnectOptions { skip_channel_gate: true, ..Default::default() });
    }
    pub fn dismiss_failed_voice_connection(&self) {
        if untracked(|| connection().connect_failed()) {
            connection().reset();
        }
    }

    pub fn disconnect_from_voice_channel(&self, reason: DisconnectReason) {
        let call = untracked(|| connection().state());
        if !call.connected && !call.connecting && call.channel.is_none() {
            return;
        }
        batch(|| {
            self.cancel_pending_server_disconnect();
            self.pending_user_move.set(None);
            stream_watch().replace(&[], false);
            self.stop_tracking();
            // Also while a private call rings, which has no connection yet: Relay would join when it is answered.
            if reason != DisconnectReason::Server && (call.connection.is_some() || call.connecting) {
                send_voice_state_disconnect(call.guild, call.connection.as_ref());
            }
            play_sound(SoundType::VoiceDisconnect, false);
            self.forget_call(call.connection.as_ref(), true);
            connection().disconnect(reason);
            if reason != DisconnectReason::Error {
                voice_session_restore().clear_snapshot();
            }
        });
    }
    /// `by_server`: the server moved this person.
    pub(super) fn disconnect_for_channel_move(&self, by_server: bool) {
        let call = untracked(|| connection().state());
        if !call.connected && !call.connecting && call.channel.is_none() {
            return;
        }
        batch(|| {
            self.cancel_pending_server_disconnect();
            stream_watch().replace(&[], false);
            self.stop_tracking();
            if !by_server && call.connection.is_some() {
                send_voice_state_disconnect(call.guild, call.connection.as_ref());
            }
            self.forget_call(call.connection.as_ref(), !by_server);
            connection().disconnect_for_channel_move();
            play_sound(SoundType::UserMove, false);
        });
    }
    fn forget_call(&self, connection: Option<&Str>, discard: bool) {
        voice_call_layout().reset();
        reset_local_media_state();
        participants().clear();
        gateway_writes().clear();
        forget_microphone();
        if let Some(connection) = connection {
            if discard {
                voice_states().remove_voice_state_connection(connection);
            }
            call_media_prefs().clear_for_call(connection);
        }
        local_voice_state().clear_connection_state(connection);
    }

    fn abort_voice_connection(&self) {
        connection().abort();
    }

    fn cancel_pending_server_disconnect(&self) {
        self.pending_server_disconnect.take();
    }
    pub(super) fn cancel_pending_server_disconnect_of(&self, id: &Str) {
        if self.pending_server_disconnect.borrow().as_ref().is_some_and(|(pending, _)| pending == id) {
            self.cancel_pending_server_disconnect();
        }
    }
    /// The server took this connection out of the channel; a new voice server may still follow.
    pub(super) fn schedule_deferred_server_disconnect(&'static self, id: &Str) {
        let timer = Timer::after(DEFERRED_DISCONNECT_TIMEOUT_MS, {
            let id = id.clone();
            move || {
                self.cancel_pending_server_disconnect();
                let gone = untracked(|| {
                    let call = connection().state();
                    let there = voice_states().get_voice_state_by_connection_id(&id).and_then(|state| state.channel_id.cloned());
                    call.connected && call.connection.as_ref() == Some(&id) && there.is_none()
                });
                if gone {
                    self.disconnect_from_voice_channel(DisconnectReason::Server);
                }
            }
        });
        *self.pending_server_disconnect.borrow_mut() = Some((id.clone(), timer));
    }

    /// `true`: the server ended this call before it had begun, and it is gone here too.
    pub(super) fn handle_current_local_removal(&self, state: &base::wire::VoiceState) -> bool {
        let Some(id) = state.connection_id.value() else { return false };
        let call = untracked(|| connection().state());
        if call.connection.as_ref() != Some(id) || state.channel_id.value().is_some() || call.connected {
            return false;
        }
        self.cancel_pending_server_disconnect();
        gateway_writes().apply_echo(None);
        if call.connecting || call.channel.is_some() {
            self.disconnect_from_voice_channel(DisconnectReason::Server);
            return true;
        }
        stream_watch().replace(&[], false);
        voice_states().remove_voice_state_connection(id);
        local_voice_state().clear_connection_state(Some(id));
        voice_session_restore().clear_snapshot();
        connection().mark_disconnected(DisconnectReason::Server);
        call_media_prefs().clear_for_call(id);
        true
    }

    pub fn handle_voice_server_update(&'static self, server: &VoiceServer) {
        relay_call_state().start();
        participants().start();
        let id = &server.connection_id;
        self.cancel_pending_server_disconnect_of(id);
        let before = untracked(|| connection().state());
        let channel = server.channel_id.cloned();
        let state = untracked(|| voice_states().get_voice_state_by_connection_id(id));
        if before.connected && channel.is_some() {
            let known = state.as_ref().and_then(|state| state.channel_id.cloned());
            if known.is_some() && known != channel {
                LOGGER.warn("a voice server that does not fit the known voice state");
                return;
            }
        }
        let moving_to = self.pending_user_move.get().map(|place| place.channel);
        if before.connecting && channel.is_some() && before.channel.is_some() && channel != before.channel && moving_to == before.channel {
            LOGGER.warn("a voice server of the channel that was left");
            return;
        }
        self.seed_local_voice_state(server, state.as_deref());
        if !connection().accept_voice_server(server) {
            return;
        }
        let was_there = before.connected && before.connection.as_ref() == Some(id) && before.channel == channel.or(before.channel);
        if !was_there {
            forget_microphone();
        }
        if !was_there && self.pending_user_move.get().is_none() {
            play_self_join_chime_once(Some(id));
        }
        self.pending_user_move.set(None);
        if let Some(place) = untracked(|| connection().state()).place() {
            navigate_to_voice_channel(place);
        }
        self.start_tracking();
        reconcile_local_audio_state();
    }

    fn seed_local_voice_state(&self, server: &VoiceServer, state: Option<&base::wire::VoiceState>) {
        let id = &server.connection_id;
        let before = untracked(|| connection().state());
        let guild = server.guild_id.cloned().or(before.guild);
        let channel = server.channel_id.cloned().or(before.channel);
        let keys = untracked(|| stream_watch().keys());
        let keys = replace_viewer_stream_connection_id(&keys, guild, channel, before.connection.as_ref(), id);
        let local = local_voice_state();
        let seed = untracked(|| {
            let silenced = is_push_to_talk_active() || input_keybind().is_push_to_mute_effective();
            LocalVoiceStateSeed {
                self_mute: Some(match state.filter(|_| !silenced).and_then(|state| state.self_mute.cloned()) {
                    Some(muted) => muted,
                    None => local.get_self_mute(),
                }),
                self_deaf: Some(state.and_then(|state| state.self_deaf.cloned()).unwrap_or_else(|| local.get_self_deaf())),
                self_video: Some(state.and_then(|state| state.self_video.cloned()).unwrap_or_else(|| local.get_self_video())),
                self_stream: Some(state.and_then(|state| state.self_stream.cloned()).unwrap_or_else(|| local.get_self_stream())),
                viewer_stream_keys: Some(keys.clone()),
                ..Default::default()
            }
        });
        local.seed_connection_state(id, &seed);
        stream_watch().replace(&keys, false);
        if let Some(me) = untracked(|| users().current_user_id()) {
            migrate_pinned_screen_share_identity(me, before.connection.as_ref(), id);
        }
    }

    pub fn handle_voice_join_queued(&'static self, guild: Id, channel: Id, retry_after_ms: f64) {
        connection().schedule_queued_join_retry(
            Place { guild: Some(guild), channel },
            retry_after_ms,
            move || send_voice_state_connect(Some(guild), channel, untracked(|| local_voice_state().get_viewer_stream_keys())),
            move || self.abort_voice_connection(),
        );
    }

    fn clear_unavailable_voice_target(&self, channel: Id, tell: bool) {
        if self.pending_user_move.get().is_some_and(|place| place.channel == channel) {
            self.pending_user_move.set(None);
        }
        connection().forget_reconnect_channel(channel);
        if tell {
            show_voice_error_modal(tr!("This voice channel is no longer available.").into());
        }
    }
    pub fn handle_channel_delete(&self, channel: Id) {
        self.clear_unavailable_voice_target(channel, false);
        if untracked(|| connection().channel()) == Some(channel) {
            self.disconnect_from_voice_channel(DisconnectReason::Server);
        }
    }
    pub fn handle_guild_delete(&self, guild: Id) {
        voice_states().handle_guild_delete(guild);
        if untracked(|| connection().connected() && connection().guild() == Some(guild)) {
            self.disconnect_from_voice_channel(DisconnectReason::Server);
        }
    }

    pub fn handle_gateway_error(&self, code: &str) {
        let call = untracked(|| connection().state());
        let Some(decision) = select_gateway_error_decision(code, call.connecting, call.connected, call.channel) else { return };
        LOGGER.warn(format!("the server says about the call: {code}"));
        if let Some(channel) = decision.unavailable_channel {
            self.clear_unavailable_voice_target(channel, true);
        }
        if decision.clear_viewer_stream_keys {
            stream_watch().replace(&[], false);
        }
        if decision.abort_connection {
            self.abort_voice_connection();
        }
        if decision.disconnect {
            self.disconnect_from_voice_channel(DisconnectReason::Server);
        }
        match decision.told {
            Some(GatewayErrorTold::UnclaimedAccount) => {
                let need = untracked(|| can_perform(users().get_current_user().as_deref(), tier_gated_actions::VOICE, false)).need;
                if let Some(need) = need {
                    ACCOUNT_GATE_FLOW.call(AccountGateFlow { action: tier_gated_actions::VOICE.into(), need, retry: None });
                }
            }
            Some(GatewayErrorTold::TimedOut) => show_voice_error_modal(tr!("You can't join while you're timed out.").into()),
            Some(GatewayErrorTold::ConnectionLimit) => {
                show_voice_error_modal(tr!("You're at this voice channel's connection limit.").into())
            }
            Some(GatewayErrorTold::E2eeRequired) => show_voice_error_modal(
                tr!("This voice channel uses end-to-end encryption, and this browser can't join encrypted calls.").into(),
            ),
            None => {}
        }
        if code == base::constants::gateway_constants::gateway_error_codes::VOICE_CHANNEL_FULL {
            show_voice_channel_full_modal();
        }
    }

    /// The window closes: the others see at once that this person is gone.
    pub fn disconnect_voice_for_terminal_unload(&self) {
        let call = untracked(|| connection().state());
        if self.terminal_unload_sent.get() || (call.channel.is_none() && call.connection.is_none()) {
            return;
        }
        self.terminal_unload_sent.set(true);
        let guild = call.guild.filter(|_| call.connection.is_some());
        send_voice_state_disconnect(guild, call.connection.as_ref());
    }

    fn start_tracking(&'static self) {
        *self.afk.borrow_mut() = Some(Timer::every(AFK_CHECK_INTERVAL_MS, move || {
            if untracked(|| self.should_move_to_afk()) {
                self.move_to_afk_channel();
            }
        }));
    }
    fn stop_tracking(&self) {
        self.afk.take();
    }
    fn should_move_to_afk(&self) -> bool {
        let call = connection().state();
        let Some(guild) = call.guild.filter(|_| call.connected).and_then(|guild| guilds().get_guild(guild)) else { return false };
        let speaking = users().current_user_id().is_some_and(|me| participants().is_speaking(me));
        if speaking || guild.afk_channel_id.is_none() || guild.afk_channel_id == call.channel || guild.afk_timeout == 0 {
            return false;
        }
        idle().get_inactive_duration_ms(host::timers::now()) >= f64::from(guild.afk_timeout) * 1000.0
    }
    fn move_to_afk_channel(&'static self) {
        let call = untracked(|| connection().state());
        let guild = call.guild.and_then(|guild| untracked(|| guilds().get_guild(guild)));
        if let Some(afk) = guild.and_then(|guild| guild.afk_channel_id) {
            self.connect_to_voice_channel(call.guild, afk, ConnectOptions::default());
        }
    }

    /// Ends the call another device of this person is in.
    pub fn disconnect_remote_device(&self, guild: Option<Id>, id: &Str) {
        if untracked(|| connection().connection_id()).as_ref() == Some(id) {
            self.disconnect_from_voice_channel(DisconnectReason::User);
            return;
        }
        voice_states().remove_voice_state_connection(id);
        send_voice_state_disconnect(guild, Some(id));
    }

    pub fn handle_logout(&self) {
        self.terminal_unload_sent.set(false);
        self.cancel_pending_server_disconnect();
        self.pending_user_move.set(None);
        stream_watch().replace(&[], false);
        self.stop_tracking();
        self.forget_call(untracked(|| connection().connection_id()).as_ref(), false);
        voice_session_restore().clear_snapshot();
        connection().cleanup();
        voice_states().clear_all_voice_states();
    }
}

pub(super) fn replace_viewer_stream_connection_id(
    keys: &[Str],
    guild: Option<Id>,
    channel: Option<Id>,
    previous: Option<&Str>,
    next: &Str,
) -> Vec<Str> {
    let (Some(channel), Some(previous)) = (channel, previous.filter(|previous| *previous != next)) else { return keys.to_vec() };
    let previous = get_stream_key(guild, Some(channel), previous);
    let mut updated: Vec<Str> = Vec::new();
    for key in keys {
        let key = if *key == previous { get_stream_key(guild, Some(channel), next) } else { key.clone() };
        if !updated.contains(&key) {
            updated.push(key);
        }
    }
    updated
}

pub(super) fn migrate_pinned_screen_share_identity(user: Id, previous: Option<&Str>, next: &Str) {
    let Some(previous) = previous.filter(|previous| *previous != next) else { return };
    let layout = voice_call_layout();
    let pinned = untracked(|| {
        layout.pinned_participant_source() == Some(PinnedSource::ScreenShare)
            && layout.pinned_participant_identity() == Some(build_voice_participant_identity(user, previous))
    });
    if pinned {
        layout.set_pinned_participant(Some(build_voice_participant_identity(user, next)), Some(PinnedSource::ScreenShare));
    }
}

/// The browser says up to three times that the page goes away; the first is enough.
fn watch_for_the_end() {
    let window = view::dom::window();
    Listener::with(&window, "pagehide", Listen::CAPTURE, |event: web::PageTransitionEvent| {
        if !event.persisted() {
            media_engine().disconnect_voice_for_terminal_unload();
        }
    })
    .forever();
    for kind in ["beforeunload", "unload"] {
        Listener::with(&window, kind, Listen::CAPTURE, |_: web::Event| media_engine().disconnect_voice_for_terminal_unload()).forever();
    }
}

/// Relay rings and joins by itself. When it stops before the call stood (declined, not answered, refused), it said why.
fn relay_went_on(now: RelayCallPhase, before: RelayCallPhase) {
    use RelayCallPhase::{Idle, Joining, Ringing};
    match (before, now) {
        (Ringing | Joining, Idle) if connection().with(|state| state.connecting) => {
            media_engine().disconnect_from_voice_channel(DisconnectReason::Server);
        }
        (Ringing, _) => connection().answered(),
        _ => {}
    }
}

pub fn start() {
    ::state::app::resettable_states::register("MediaEngine", || media_engine().handle_logout());
    watch_for_the_end();
    input_keybind().set_voice_activity_denied_resolver(|| {
        let call = connection().state();
        ::state::voice::voice_permission_utils::is_voice_activity_permission_denied(call.guild, call.channel)
    });
    ::state::sound().set_self_deafened_resolver(|| local_voice_state().get_self_deaf());
    rx::reaction(
        || (local_voice_state().get_self_mute(), local_voice_state().get_self_deaf()),
        |_, _| reconcile_local_audio_state(),
    )
    .forever();
    rx::reaction(|| connection().connect_failed(), |failed, _| {
        if failed {
            toast_commands::brief_error(tr!("Couldn't connect to voice. Please try again."));
        }
    })
    .forever();
    rx::reaction(|| relay_call_state().phase(), relay_went_on).forever();
    rx::reaction(|| relay_call_state().error(), |message, _| {
        if let Some(message) = message {
            toast_commands::error(message);
            relay_call_state().clear_error();
            // Refused before it rang or joined: nothing more will come.
            if relay_call_state().phase() == RelayCallPhase::Idle && connection().with(|state| state.connecting) {
                media_engine().disconnect_from_voice_channel(DisconnectReason::Server);
            }
        }
    })
    .forever();
}

/// `VoiceStateSyncPartial` of a camera or share that began or ended elsewhere.
pub fn sync_viewer_stream_keys(keys: Vec<Str>) {
    sync_local_voice_state_with_server(VoiceStatePartial { viewer_stream_keys: Some(keys), ..Default::default() });
}
