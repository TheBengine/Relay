// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadPanel.ts

use base::Id;
use rx::{Obs, ObsMap};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadCreateTarget {
    pub parent_id: Id,
    pub message_id: Option<Id>,
}

#[derive(Default)]
pub struct ThreadPanelStore {
    create_target: Obs<Option<ThreadCreateTarget>>,
    create_cooldowns: ObsMap<Id, f64>,
}

impl ThreadPanelStore {
    pub fn create_target(&self) -> Option<ThreadCreateTarget> {
        self.create_target.get()
    }
    pub fn get_create_cooldown_until(&self, parent_id: Id) -> f64 {
        self.create_cooldowns.get(&parent_id).unwrap_or(0.0)
    }
    pub fn start_create_cooldown(&self, parent_id: Id, seconds: f64) {
        if seconds > 0.0 {
            self.create_cooldowns.insert(parent_id, base::time::now() + seconds * 1000.0);
        }
    }
    pub fn get_create_target(&self, parent_id: Id) -> Option<ThreadCreateTarget> {
        self.create_target.get().filter(|target| target.parent_id == parent_id)
    }
    pub fn open_create(&self, parent_id: Id, message_id: Option<Id>) {
        self.create_target.set(Some(ThreadCreateTarget { parent_id, message_id }));
    }
    pub fn close_create(&self) {
        self.create_target.set(None);
    }
    pub fn reset(&self) {
        rx::batch(|| {
            self.create_target.set(None);
            self.create_cooldowns.clear();
        });
    }
}

rx::store!(pub fn thread_panel() -> ThreadPanelStore = ThreadPanelStore::default(););
