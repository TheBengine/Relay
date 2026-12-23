// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserNote.ts

use base::{Id, Str};
use host::log::Logger;
use rx::ObsMap;
use std::collections::BTreeMap;

const LOGGER: Logger = Logger::new("UserNote");

#[derive(Default)]
pub struct UserNoteStore {
    notes: ObsMap<Id, Str>,
}

impl UserNoteStore {
    pub fn load_notes(&self, notes: &BTreeMap<Id, Str>) {
        LOGGER.debug("Loading user notes");
        self.notes.replace(notes.iter().map(|(id, note)| (*id, note.clone())));
    }

    pub fn update_user_note(&self, user_id: Id, note: &str) {
        if note.is_empty() {
            self.notes.remove(&user_id);
            LOGGER.debug(format!("Removed note for user {user_id}"));
        } else {
            self.notes.insert(user_id, note.to_string().into());
            LOGGER.debug(format!("Updated note for user {user_id}"));
        }
    }

    pub fn get_user_note(&self, user_id: Id) -> Str {
        self.notes.get(&user_id).unwrap_or(Str::EMPTY)
    }
}

rx::store!(pub fn user_note() -> UserNoteStore = UserNoteStore::default(););
