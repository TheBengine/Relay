// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/packages/voice_engine_v2/src (the part that writes the own voice state to the server)

// What this window wants, what is on its way and what the server last said. Nothing is sent twice.

use super::connection::connection;
use super::voice_channel_connector::send;
use base::{Id, Str};
use host::gateway::VoiceStateUpdate;
use rx::untracked;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GatewayVoiceState {
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub self_video: bool,
    pub self_stream: bool,
}

impl GatewayVoiceState {
    fn same_flags(&self, other: &Self) -> bool {
        (self.self_mute, self.self_deaf, self.self_video, self.self_stream)
            == (other.self_mute, other.self_deaf, other.self_video, other.self_stream)
    }
}

#[derive(Default)]
pub struct GatewayWrites {
    desired: Cell<Option<GatewayVoiceState>>,
    pending: Cell<Option<GatewayVoiceState>>,
    reported: Cell<Option<GatewayVoiceState>>,
}

impl GatewayWrites {
    pub fn set_desired(&self, desired: GatewayVoiceState) {
        self.desired.set(Some(desired));
        if let Some(write) = self.next_write(untracked(|| connection().connected())) {
            self.pending.set(Some(write));
            send_flags(write, None);
        }
    }
    fn next_write(&self, connected: bool) -> Option<GatewayVoiceState> {
        let desired = self.desired.get().filter(|_| connected)?;
        if let Some(reported) = self.reported.get() {
            if reported.channel.is_some_and(|channel| Some(channel) != desired.channel) || reported.same_flags(&desired) {
                return None;
            }
        }
        (self.pending.get() != Some(desired)).then_some(desired)
    }
    /// Is what the server says new, or an answer to something that is no longer wanted?
    pub fn should_apply_echo(&self, told: &GatewayVoiceState) -> bool {
        self.pending.get().is_none() || self.desired.get().is_some_and(|desired| desired.same_flags(told))
    }
    pub fn apply_echo(&self, told: Option<GatewayVoiceState>) {
        self.reported.set(told);
        let Some(told) = told else {
            self.pending.set(None);
            return;
        };
        if self.pending.get().is_some_and(|pending| pending.same_flags(&told)) {
            self.pending.set(None);
        }
        if let Some(write) = self.next_write(untracked(|| connection().connected())) {
            self.pending.set(Some(write));
            send_flags(write, None);
        }
    }
    pub fn clear(&self) {
        self.desired.set(None);
        self.pending.set(None);
        self.reported.set(None);
    }
}

/// `syncVoiceStateToServer`
pub fn send_flags(state: GatewayVoiceState, viewer_stream_keys: Option<Vec<Str>>) {
    let Some(connection) = untracked(|| connection().connection_id()) else { return };
    send(&VoiceStateUpdate {
        guild_id: state.guild,
        channel_id: state.channel,
        self_mute: state.self_mute,
        self_deaf: state.self_deaf,
        self_video: state.self_video,
        self_stream: state.self_stream,
        viewer_stream_keys,
        connection_id: Some(connection),
        p2p: None,
    });
}

rx::store!(pub fn gateway_writes() -> GatewayWrites = GatewayWrites::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn state(self_mute: bool) -> GatewayVoiceState {
        GatewayVoiceState { guild: None, channel: Some(Id::from(1)), self_mute, self_deaf: false, self_video: false, self_stream: false }
    }

    #[test]
    fn nothing_is_sent_twice() {
        let writes = GatewayWrites::default();
        writes.reported.set(Some(state(false)));
        writes.desired.set(Some(state(false)));
        assert_eq!(writes.next_write(true), None);
        writes.desired.set(Some(state(true)));
        assert_eq!(writes.next_write(false), None);
        assert_eq!(writes.next_write(true), Some(state(true)));
        writes.pending.set(Some(state(true)));
        assert_eq!(writes.next_write(true), None);
        assert!(!writes.should_apply_echo(&state(false)));
        assert!(writes.should_apply_echo(&state(true)));
        writes.apply_echo(Some(state(true)));
        assert_eq!(writes.pending.get(), None);
    }
}
