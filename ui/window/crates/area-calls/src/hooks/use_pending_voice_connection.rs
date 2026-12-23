// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/hooks/usePendingVoiceConnection.tsx

use crate::commands::join_voice::start_connection;
use crate::engine::connection::{connection, Place};
use base::{Id, Str};
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct PendingVoiceConnection {
    pub is_pending: bool,
    guild: Option<Id>,
    channel: Option<Id>,
    pending: State<bool>,
}

impl PendingVoiceConnection {
    pub fn start_connection(&self, skip_confirm: bool, initial_viewer_stream_keys: Vec<Str>) {
        let Some(channel) = self.channel else { return };
        start_connection(self.guild, channel, skip_confirm, initial_viewer_stream_keys);
        self.pending.set(true);
    }
    pub fn mark_pending(&self) {
        self.pending.set(true);
    }
    pub fn cancel(&self) {
        self.pending.set(false);
    }
}

/// Waits for this window to be in the channel, then runs `on_connected` once.
pub fn use_pending_voice_connection(guild: Option<Id>, channel: Option<Id>, on_connected: impl Fn() + 'static) -> PendingVoiceConnection {
    let pending = use_state(|| false);
    let told = use_latest(move |()| on_connected());
    let call = connection().state();
    let is_target = channel.is_some_and(|channel| call.place() == Some(Place { guild, channel }));
    let is_pending = pending.get();
    let (connected, connecting, failed) = (call.connected, call.connecting, call.failed.is_some());
    use_effect((is_pending, is_target, connected, connecting, failed), move || {
        if !is_pending {
            return;
        }
        if failed {
            pending.set(false);
        } else if is_target && connected {
            pending.set(false);
            told.run();
        } else if !connecting && !is_target {
            pending.set(false);
        }
    });
    PendingVoiceConnection { is_pending: is_pending || (is_target && connecting), guild, channel, pending }
}
