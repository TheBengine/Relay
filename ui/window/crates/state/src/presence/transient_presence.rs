// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/TransientPresence.ts

use base::constants::status_constants::status_types;
use base::{time, Id, Str};
use host::timers::Timer;
use rx::ObsMap;
use std::cell::RefCell;

const PRESENCE_TTL_MS: f64 = 5.0 * time::MINUTE;
const CLEANUP_INTERVAL_MS: i32 = 60_000;

/// Statuses that somebody told in passing; they count for five minutes.
#[derive(Default)]
pub struct TransientPresenceStore {
    /// The status and when it was told.
    presences: ObsMap<Id, (Str, f64)>,
    cleanup_interval: RefCell<Option<Timer>>,
}

impl TransientPresenceStore {
    fn start_cleanup(&self) {
        if self.cleanup_interval.borrow().is_none() {
            let timer = Timer::every(CLEANUP_INTERVAL_MS, || transient_presence().prune_stale());
            *self.cleanup_interval.borrow_mut() = Some(timer);
        }
    }

    fn prune_stale(&self) {
        let now = time::now();
        rx::batch(|| {
            for id in rx::untracked(|| self.presences.keys()) {
                if rx::untracked(|| self.presences.get(&id)).is_some_and(|(_, at)| now - at > PRESENCE_TTL_MS) {
                    self.presences.remove(&id);
                }
            }
        });
        self.stop_cleanup_if_idle();
    }

    pub fn update_presences(&self, presences: &[(Id, Str)]) {
        let now = time::now();
        rx::batch(|| {
            for (user_id, status) in presences {
                self.presences.insert(*user_id, (status.clone(), now));
            }
        });
        if !presences.is_empty() {
            self.start_cleanup();
        }
    }

    pub fn get_status(&self, user_id: Id) -> Str {
        self.get_transient_status(user_id).unwrap_or(Str::Static(status_types::OFFLINE))
    }

    pub fn get_transient_status(&self, user_id: Id) -> Option<Str> {
        self.presences.get(&user_id).filter(|(_, at)| time::now() - at <= PRESENCE_TTL_MS).map(|(status, _)| status)
    }

    pub fn clear_presence(&self, user_id: Id) {
        self.presences.remove(&user_id);
        self.stop_cleanup_if_idle();
    }

    pub fn clear(&self) {
        self.presences.clear();
        self.stop_cleanup_if_idle();
    }

    fn stop_cleanup_if_idle(&self) {
        if rx::untracked(|| self.presences.is_empty()) {
            let timer = self.cleanup_interval.take();
            drop(timer);
        }
    }
}

rx::store!(pub fn transient_presence() -> TransientPresenceStore = TransientPresenceStore::default(););
