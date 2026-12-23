// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/RecoveryKitStatus.ts

use base::wire::{RecoveryKitStatusResponse, When};
use base::Id;
use rx::{ObsMap, ObsSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecoveryKitStatusEntry {
    pub has_recovery_kit: bool,
    pub created_at: Option<f64>,
}

#[derive(Default)]
pub struct RecoveryKitStatusStore {
    entries: ObsMap<Id, RecoveryKitStatusEntry>,
    dismissed_reminders: ObsSet<Id>,
}

fn reminder_key(user_id: Id) -> String {
    format!("RecoveryKitReminderDismissed:{user_id}")
}

fn prompt_key(user_id: Id) -> String {
    format!("RecoveryKitPromptShown:{user_id}")
}

fn is_noted(key: &str) -> bool {
    host::storage::app().get(key).is_some_and(|value| value == "true")
}

impl RecoveryKitStatusStore {
    pub fn set_status(&self, user_id: Id, status: &RecoveryKitStatusResponse) {
        let created_at = status.created_at.cloned().map(When::ms);
        self.entries.insert(user_id, RecoveryKitStatusEntry { has_recovery_kit: status.has_recovery_kit, created_at });
    }

    pub fn get(&self, user_id: Id) -> Option<RecoveryKitStatusEntry> {
        self.entries.get(&user_id)
    }

    pub fn is_reminder_dismissed(&self, user_id: Id) -> bool {
        self.dismissed_reminders.contains(&user_id) || is_noted(&reminder_key(user_id))
    }

    pub fn dismiss_reminder(&self, user_id: Id) {
        self.dismissed_reminders.insert(user_id);
        host::storage::app().set(&reminder_key(user_id), "true");
    }

    pub fn has_shown_prompt(&self, user_id: Id) -> bool {
        is_noted(&prompt_key(user_id))
    }

    pub fn mark_prompt_shown(&self, user_id: Id) {
        host::storage::app().set(&prompt_key(user_id), "true");
    }
}

rx::store!(pub fn recovery_kit_status() -> RecoveryKitStatusStore = RecoveryKitStatusStore::default(););
