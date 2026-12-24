// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/VoiceStreamWatchState.ts (with the watch intents of VoiceMediaGraph.ts)

// Whose screens this window watches. Relay's engine decodes what the server is told here.

use super::local_audio::{sync_local_voice_state_with_server, VoiceStatePartial};
use super::stream_keys::{get_stream_key, normalize_stream_guild, parse_stream_key};
use super::voice_participant_identity::parse_voice_participant_identity;
use crate::state::voice_call_layout::{voice_call_layout, PinnedSource};
use base::{Id, Str};
use host::timers::Timer;
use rx::{untracked, Obs};
use ::state::local_voice_state;
use ::state::voice::voice_states::normalize_viewer_stream_keys;
use std::cell::RefCell;

/// A share that starts again within this time is still watched.
const PUBLISHER_REPUBLISH_GRACE_MS: u32 = 4000;

#[derive(Default)]
pub struct StreamWatch {
    keys: Obs<Vec<Str>>,
    deferred: RefCell<Vec<(Str, Timer)>>,
}

rx::store!(pub fn stream_watch() -> StreamWatch = StreamWatch::default(););

pub fn get_stream_key_for_participant_identity(guild: Option<Id>, channel: Option<Id>, identity: &str) -> Option<Str> {
    let (_, connection) = parse_voice_participant_identity(identity);
    Some(get_stream_key(guild, Some(channel?), &connection?))
}

fn clear_pinned_screen_share_if_matches(key: &str, guild: Option<Id>, channel: Option<Id>) {
    let layout = voice_call_layout();
    let pinned = untracked(|| match layout.pinned_participant_source() {
        Some(PinnedSource::ScreenShare) => {
            layout.pinned_participant_identity().and_then(|identity| get_stream_key_for_participant_identity(guild, channel, &identity))
        }
        _ => None,
    });
    if pinned.is_some_and(|pinned| *pinned == *key) {
        layout.set_pinned_participant(None, None);
    }
}

impl StreamWatch {
    pub fn keys(&self) -> Vec<Str> {
        self.keys.get()
    }
    pub fn is_watched(&self, key: &str) -> bool {
        self.keys.with(|keys| keys.iter().any(|known| **known == *key))
    }

    /// `true`: it is another list now.
    fn set(&self, keys: &[Str], sync: bool) -> bool {
        let keys = normalize_viewer_stream_keys(keys);
        let changed = untracked(|| local_voice_state().get_viewer_stream_keys()) != keys;
        let membership_changed = self.keys.get_untracked() != keys;
        self.keys.set(keys.clone());
        self.deferred.borrow_mut().retain(|(key, _)| keys.contains(key));
        if changed {
            local_voice_state().update_viewer_stream_keys(&keys);
            if sync {
                sync_local_voice_state_with_server(VoiceStatePartial { viewer_stream_keys: Some(keys), ..Default::default() });
            }
        }
        membership_changed
    }

    pub fn replace(&self, keys: &[Str], sync: bool) -> bool {
        self.deferred.borrow_mut().clear();
        self.set(keys, sync)
    }
    pub fn add(&self, key: &Str) {
        self.cancel_deferred_stop(key);
        let mut keys = self.keys.get_untracked();
        if !keys.contains(key) {
            keys.push(key.clone());
        }
        self.set(&keys, true);
    }
    pub fn stop(&self, key: &Str, guild: Option<Id>, channel: Option<Id>) -> bool {
        let mut keys = self.keys.get_untracked();
        keys.retain(|known| known != key);
        let stopped = self.set(&keys, true);
        if stopped {
            clear_pinned_screen_share_if_matches(key, guild, channel);
        }
        stopped
    }
    pub fn defer_stop(&'static self, key: &Str, guild: Option<Id>, channel: Option<Id>) {
        if !untracked(|| self.is_watched(key)) || self.deferred.borrow().iter().any(|(known, _)| known == key) {
            return;
        }
        let timer = Timer::after(PUBLISHER_REPUBLISH_GRACE_MS, {
            let key = key.clone();
            move || {
                self.stop(&key, guild, channel);
            }
        });
        self.deferred.borrow_mut().push((key.clone(), timer));
    }
    pub fn cancel_deferred_stop(&self, key: &str) -> bool {
        let mut deferred = self.deferred.borrow_mut();
        let before = deferred.len();
        deferred.retain(|(known, _)| **known != *key);
        deferred.len() != before
    }
    /// Shares of this channel that ended while nobody looked.
    pub fn prune_inactive(&self, guild: Option<Id>, channel: Id, is_stream_active: impl Fn(&str) -> bool) {
        let guild = normalize_stream_guild(guild);
        let current = self.keys.get_untracked();
        let gone: Vec<Str> = current
            .iter()
            .filter(|key| {
                parse_stream_key(key)
                    .is_some_and(|parsed| parsed.channel == Some(channel) && parsed.guild == guild && !is_stream_active(&parsed.connection))
            })
            .cloned()
            .collect();
        if gone.is_empty() {
            return;
        }
        let left: Vec<Str> = current.into_iter().filter(|key| !gone.contains(key)).collect();
        if self.set(&left, true) {
            gone.iter().for_each(|key| clear_pinned_screen_share_if_matches(key, guild, Some(channel)));
        }
    }
}
