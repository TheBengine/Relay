// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageReferences.ts

#[derive(Default)]
pub struct MessageReferencesStore {}

rx::store!(pub fn message_references() -> MessageReferencesStore = MessageReferencesStore::default(););
