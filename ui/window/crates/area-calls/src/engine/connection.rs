// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/v2/VoiceEngineV2AppConnectionHostAdapter.ts
// (with VoiceConnectionStateMachine.ts, VoiceConnectionThrottle.ts and VoiceEngineV2AppReconnectPolicy.ts)

// Relay's voice engine connects by itself, outside the window. So the answer of the server is the connection here:
// there is no room that could fail, and no change of region.

use crate::relay::call_state::{relay_call_state, RelayCallPhase};
use base::{Id, Str};
use host::gateway::event::VoiceServer;
use host::log::Logger;
use host::timers::{now, Timer};
use rx::{batch, untracked, Obs};
use ::state::local_voice_state;
use std::cell::{Cell, RefCell};

const LOGGER: Logger = Logger::new("VoiceConnection");
const VOICE_SERVER_TIMEOUT_MS: u32 = 20_000;
const CONNECT_THROTTLE_MS: f64 = 1000.0;
const RECONNECT_WINDOW_MS: f64 = 30_000.0;
const MAX_QUEUED_JOIN_RETRIES: u32 = 30;
const MAX_QUEUED_JOIN_DELAY_MS: f64 = 30_000.0;
const QUEUED_JOIN_MIN_JITTER_MS: f64 = 1000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DisconnectReason {
    User,
    Error,
    Server,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalDisconnectReason {
    User,
    Error,
    Server,
    Abort,
    ChannelMove,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub guild: Option<Id>,
    pub channel: Id,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct ConnectionState {
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub connecting: bool,
    pub connected: bool,
    pub reconnecting: bool,
    pub endpoint: Option<Str>,
    pub connection: Option<Str>,
    pub local_disconnect_reason: Option<LocalDisconnectReason>,
    pub failed: Option<Place>,
    /// Since when it is connected.
    pub since: Option<f64>,
}

impl ConnectionState {
    pub fn place(&self) -> Option<Place> {
        self.channel.map(|channel| Place { guild: self.guild, channel })
    }
}

#[derive(Default)]
struct Reconnect {
    last: Obs<Option<Place>>,
    should: Obs<bool>,
    lost_at: Cell<f64>,
}

#[derive(Default)]
pub struct Connection {
    state: Obs<ConnectionState>,
    attempt: Cell<u32>,
    last_request: Cell<Option<f64>>,
    reconnect: Reconnect,
    server_timeout: RefCell<Option<Timer>>,
    queued_retry: RefCell<Option<Timer>>,
    /// Attempt and how often it was asked again.
    queued_retries: Cell<(u32, u32)>,
}

impl Connection {
    pub fn state(&self) -> ConnectionState {
        self.state.get()
    }
    pub fn with<R>(&self, f: impl FnOnce(&ConnectionState) -> R) -> R {
        self.state.with(f)
    }
    pub fn guild(&self) -> Option<Id> {
        self.with(|state| state.guild)
    }
    pub fn channel(&self) -> Option<Id> {
        self.with(|state| state.channel)
    }
    pub fn connection_id(&self) -> Option<Str> {
        self.with(|state| state.connection.clone())
    }
    pub fn connected(&self) -> bool {
        self.with(|state| state.connected)
    }
    pub fn connect_failed(&self) -> bool {
        self.with(|state| state.failed.is_some())
    }
    pub fn last_connected_channel(&self) -> Option<Place> {
        self.reconnect.last.get()
    }
    pub fn should_auto_reconnect(&self) -> bool {
        self.reconnect.should.get()
            && self.last_connected_channel().is_some_and(|place| place.guild.is_some())
            && now() - self.reconnect.lost_at.get() <= RECONNECT_WINDOW_MS
    }

    fn change(&self, change: impl FnOnce(&mut ConnectionState)) {
        let mut state = self.state.get_untracked();
        let was = state.connection.clone();
        change(&mut state);
        let connection = state.connection.clone();
        batch(|| {
            self.state.set(state);
            if connection != was {
                local_voice_state().set_active_connection_id(connection);
            }
        });
    }
    fn next_attempt(&self) {
        self.attempt.set(self.attempt.get().wrapping_add(1));
    }

    /// `false`: it was asked for just before.
    pub fn start_connection(&'static self, place: Place) -> bool {
        if self.last_request.get().is_some_and(|at| now() - at < CONNECT_THROTTLE_MS) {
            LOGGER.warn("connection throttled");
            return false;
        }
        self.expect(place);
        true
    }
    /// The server says this connection is somewhere, so its voice server is on the way.
    pub fn recover_connection_expectation(&'static self, place: Place) {
        self.expect(place);
    }
    fn expect(&'static self, place: Place) {
        self.last_request.set(Some(now()));
        self.next_attempt();
        self.change(|state| {
            *state = ConnectionState { guild: place.guild, channel: Some(place.channel), connecting: true, ..Default::default() };
        });
        self.schedule_server_timeout();
    }

    fn schedule_server_timeout(&'static self) {
        let attempt = self.attempt.get();
        *self.server_timeout.borrow_mut() = Some(Timer::after(VOICE_SERVER_TIMEOUT_MS, move || {
            let state = untracked(|| self.state());
            if self.attempt.get() != attempt || !state.connecting {
                return;
            }
            // A private call rings for as long as the server lets it; `answered` counts anew.
            if untracked(|| relay_call_state().phase()) == RelayCallPhase::Ringing {
                self.schedule_server_timeout();
                return;
            }
            LOGGER.warn("the server did not say where the call is");
            self.fail();
            // Always: Relay must not go on into a call that this window has given up.
            super::voice_channel_connector::send_voice_state_disconnect(state.guild, state.connection.as_ref());
        }));
    }
    /// The private call rang and was answered: the joining begins only now.
    pub(super) fn answered(&'static self) {
        if untracked(|| self.with(|state| state.connecting)) {
            self.schedule_server_timeout();
        }
    }
    fn clear_waiting(&self) {
        self.server_timeout.take();
        self.queued_retry.take();
    }

    fn fail(&self) {
        self.change(|state| {
            state.failed = state.place();
            state.connecting = false;
            state.connected = false;
            state.reconnecting = false;
            state.guild = None;
            state.channel = None;
            state.endpoint = None;
            state.local_disconnect_reason = Some(LocalDisconnectReason::Error);
        });
        self.set_reconnect_state(DisconnectReason::Error);
    }

    /// The voice server of the call. `true`: it is this window's, and the call goes on there.
    pub fn accept_voice_server(&self, server: &VoiceServer) -> bool {
        let state = untracked(|| self.state());
        let guild = server.guild_id.cloned();
        let channel = server.channel_id.cloned();
        let Some(expected) = state.channel else { return false };
        if guild != state.guild {
            LOGGER.warn("a voice server of another community");
            return false;
        }
        if !state.connected && channel.is_some_and(|channel| channel != expected) {
            LOGGER.warn("a voice server of another channel");
            return false;
        }
        self.clear_waiting();
        let place = Place { guild, channel: channel.unwrap_or(expected) };
        self.change(|state| {
            *state = ConnectionState {
                guild: place.guild,
                channel: Some(place.channel),
                connected: true,
                endpoint: server.endpoint.cloned(),
                connection: Some(server.connection_id.clone()),
                since: Some(now()),
                ..Default::default()
            };
        });
        self.reconnect.last.set(Some(place));
        self.reconnect.should.set(false);
        // Relay tells of the running streams again, and sends their buffers again: some began before this call stood.
        super::own_media::invoke("call.state", serde_json::json!({}));
        true
    }

    pub fn mark_disconnected(&self, reason: DisconnectReason) {
        self.disconnect(reason);
    }
    pub fn disconnect(&self, reason: DisconnectReason) {
        self.clear_waiting();
        self.next_attempt();
        self.change(|state| {
            if reason == DisconnectReason::Error && state.connecting {
                state.failed = state.place();
            } else {
                state.failed = None;
            }
            state.guild = None;
            state.channel = None;
            state.connecting = false;
            state.connected = false;
            state.reconnecting = false;
            state.endpoint = None;
            if reason == DisconnectReason::User {
                state.connection = None;
            }
            state.local_disconnect_reason = Some(match reason {
                DisconnectReason::User => LocalDisconnectReason::User,
                DisconnectReason::Error => LocalDisconnectReason::Error,
                DisconnectReason::Server => LocalDisconnectReason::Server,
            });
        });
        self.set_reconnect_state(reason);
    }
    /// The next channel follows at once; the connection keeps its name until then.
    pub fn disconnect_for_channel_move(&self) {
        self.clear_waiting();
        self.next_attempt();
        self.change(|state| {
            *state = ConnectionState {
                connection: state.connection.clone(),
                local_disconnect_reason: Some(LocalDisconnectReason::ChannelMove),
                ..Default::default()
            };
        });
    }
    pub fn abort(&self) {
        self.clear_waiting();
        self.next_attempt();
        self.last_request.set(None);
        self.change(|state| *state = ConnectionState { local_disconnect_reason: Some(LocalDisconnectReason::Abort), ..Default::default() });
    }
    pub fn reset(&self) {
        self.clear_waiting();
        self.next_attempt();
        self.last_request.set(None);
        self.change(|state| *state = ConnectionState::default());
    }
    /// Another account signs in.
    pub fn cleanup(&self) {
        self.reset();
        self.reconnect.last.set(None);
        self.reconnect.should.set(false);
    }

    fn set_reconnect_state(&self, reason: DisconnectReason) {
        self.reconnect.lost_at.set(now());
        self.reconnect.should.set(reason == DisconnectReason::Error);
    }
    pub fn mark_reconnection_attempted(&self) {
        self.reconnect.should.set(false);
    }
    pub fn forget_reconnect_channel(&self, channel: Id) {
        if self.reconnect.last.get_untracked().is_some_and(|place| place.channel == channel) {
            self.reconnect.last.set(None);
            self.reconnect.should.set(false);
        }
    }

    /// The channel is being filled: the server asks to come again a little later.
    pub fn schedule_queued_join_retry(&'static self, place: Place, retry_after_ms: f64, resend: impl Fn() + 'static, give_up: impl Fn() + 'static) {
        let state = untracked(|| self.state());
        if state.connected || state.place() != Some(place) {
            return;
        }
        let attempt = self.attempt.get();
        let (of, count) = self.queued_retries.get();
        let count = if of == attempt { count + 1 } else { 1 };
        self.queued_retries.set((attempt, count));
        if count > MAX_QUEUED_JOIN_RETRIES {
            self.queued_retry.take();
            give_up();
            return;
        }
        let delay = retry_after_ms.clamp(0.0, MAX_QUEUED_JOIN_DELAY_MS);
        let jitter = (random() * QUEUED_JOIN_MIN_JITTER_MS.max(delay / 2.0)).floor();
        *self.queued_retry.borrow_mut() = Some(Timer::after(delay + jitter, move || {
            if self.attempt.get() != attempt || untracked(|| self.connected()) {
                return;
            }
            resend();
        }));
        self.schedule_server_timeout();
    }
}

fn random() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Math::random();
    #[cfg(not(target_arch = "wasm32"))]
    return 0.5;
}

rx::store!(pub fn connection() -> Connection = Connection::default(););

#[cfg(test)]
mod tests {
    use super::*;
    use host::timers::pass;

    fn server(channel: u64, connection: &str) -> VoiceServer {
        serde_json::from_value(serde_json::json!({
            "token": "relay", "endpoint": "wss://relay.invalid", "connection_id": connection, "guild_id": "1", "channel_id": channel.to_string(),
        }))
        .expect("a voice server")
    }
    fn place(channel: u64) -> Place {
        Place { guild: Some(Id(1)), channel: Id(channel) }
    }

    #[test]
    fn joins_moves_and_leaves() {
        let call = connection();
        assert!(!call.accept_voice_server(&server(2, "a")), "nobody asked for it");
        assert!(call.start_connection(place(2)) && call.with(|state| state.connecting));
        assert!(!call.start_connection(place(3)), "twice within a second");
        assert!(!call.accept_voice_server(&server(3, "a")));
        assert!(call.accept_voice_server(&server(2, "a")));
        assert_eq!((call.connected(), call.connection_id().as_deref()), (true, Some("a")));
        assert!(call.accept_voice_server(&server(3, "a")), "the server moves this person");
        assert_eq!(call.channel(), Some(Id(3)));
        call.disconnect_for_channel_move();
        assert_eq!((call.channel(), call.connection_id().as_deref()), (None, Some("a")));
        call.disconnect(DisconnectReason::User);
        assert_eq!((call.connection_id(), call.should_auto_reconnect()), (None, false));
    }

    #[test]
    fn no_answer_fails_and_comes_back() {
        let call = connection();
        assert!(call.start_connection(place(2)) && call.accept_voice_server(&server(2, "a")));
        pass(2000.0);
        assert!(call.start_connection(place(2)));
        pass(20_001.0);
        assert!(call.connect_failed() && !call.with(|state| state.connecting) && call.should_auto_reconnect());
        pass(30_001.0);
        assert!(!call.should_auto_reconnect());
    }

    #[test]
    fn a_call_that_rings_long_does_not_fail() {
        let call = connection();
        let relay = relay_call_state();
        relay.tell_phase("ringing");
        assert!(call.start_connection(place(2)));
        pass(44_000.0);
        assert!(call.with(|state| state.connecting) && !call.connect_failed());
        relay.tell_phase("joining");
        call.answered();
        pass(19_000.0);
        assert!(!call.connect_failed(), "the joining has its own time");
        assert!(call.accept_voice_server(&server(2, "a")) && call.connected());
        pass(30_000.0);
        assert!(call.connected());
    }
}
