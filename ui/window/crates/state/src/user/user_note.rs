// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserNote.ts

#[derive(Default)]
pub struct UserNoteStore {}

rx::store!(pub fn user_note() -> UserNoteStore = UserNoteStore::default(););
