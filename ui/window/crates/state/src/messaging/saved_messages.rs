// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/SavedMessages.ts

#[derive(Default)]
pub struct SavedMessagesStore {}

rx::store!(pub fn saved_messages() -> SavedMessagesStore = SavedMessagesStore::default(););
