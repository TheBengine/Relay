// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/VoiceSessionRestore.ts and
// features/voice/engine/media_engine_facade/VoiceSessionRestoreSync.ts

//! The call this person was in when the window ended without leaving it. The next start offers to go back.

use crate::local_voice_state;
use crate::slots::VOICE_CONNECTION;
use base::Id;
use host::storage::persist;
use host::timers::{now, Timer};
use rx::{reaction, untracked, Obs};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

const DECAY_MS: f64 = 5.0 * 60_000.0;
const HEARTBEAT_MS: f64 = 60_000.0;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSnapshot {
    #[serde(rename = "userId")]
    pub user: Id,
    #[serde(rename = "guildId")]
    pub guild: Option<Id>,
    #[serde(rename = "channelId")]
    pub channel: Id,
    pub self_video: bool,
    pub self_stream: bool,
    pub updated_at: f64,
}
impl VoiceSnapshot {
    fn is_expired(&self) -> bool {
        !self.updated_at.is_finite() || now() - self.updated_at > DECAY_MS
    }
}

#[derive(Default)]
pub struct VoiceSessionRestoreStore {
    snapshot: Obs<Option<VoiceSnapshot>>,
    is_hydrated: Obs<bool>,
    expiration: RefCell<Option<Timer>>,
}
rx::store!(pub fn voice_session_restore() -> VoiceSessionRestoreStore = VoiceSessionRestoreStore::default(););

impl VoiceSessionRestoreStore {
    pub fn is_hydrated(&self) -> bool {
        self.is_hydrated.get()
    }
    pub fn get_snapshot_for_user(&self, user: Option<Id>) -> Option<VoiceSnapshot> {
        self.snapshot.get().filter(|snapshot| Some(snapshot.user) == user && !snapshot.is_expired())
    }
    pub fn clear_snapshot(&self) {
        self.snapshot.set(None);
        self.expiration.take();
    }
    pub fn clear_snapshot_for_channel(&self, channel: Id) {
        if self.snapshot.get_untracked().is_some_and(|snapshot| snapshot.channel == channel) {
            self.clear_snapshot();
        }
    }
    fn save(&'static self, snapshot: VoiceSnapshot) {
        self.snapshot.set(Some(snapshot));
        self.schedule_expiration();
    }
    fn schedule_expiration(&'static self) {
        let left = self.snapshot.get_untracked().map(|snapshot| DECAY_MS - (now() - snapshot.updated_at));
        *self.expiration.borrow_mut() = left.map(|left| Timer::after(left.max(0.0) + 1.0, move || self.clear_snapshot()));
    }
    fn save_current(&'static self) {
        untracked(|| {
            let call = VOICE_CONNECTION.is_filled().then(|| VOICE_CONNECTION.call(())).filter(|call| call.connected);
            let (Some(call), Some(user)) = (call, host::session::session().user_id()) else { return };
            let Some(channel) = call.channel else { return };
            let own = local_voice_state();
            self.save(VoiceSnapshot {
                user,
                guild: call.guild,
                channel,
                self_video: own.get_self_video(),
                self_stream: own.get_self_stream(),
                updated_at: now(),
            });
        });
    }
}

pub(super) fn start() {
    let store = voice_session_restore();
    persist("VoiceSessionRestore")
        .field("snapshot", &store.snapshot)
        .on_rehydrated(move |_| {
            if store.snapshot.get_untracked().is_some_and(|snapshot| snapshot.is_expired()) {
                store.clear_snapshot();
            }
            store.schedule_expiration();
            store.is_hydrated.set(true);
        })
        .start();
    reaction(
        || {
            let own = local_voice_state();
            let call = VOICE_CONNECTION.is_filled().then(|| VOICE_CONNECTION.call(()));
            let place = call.map(|call| (call.connected, call.guild, call.channel));
            (host::session::session().user_id(), place, own.get_self_video(), own.get_self_stream())
        },
        move |_, _| store.save_current(),
    )
    .forever();
    std::mem::forget(Timer::every(HEARTBEAT_MS, move || store.save_current()));
}
