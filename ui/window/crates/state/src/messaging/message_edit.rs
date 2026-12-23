// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageEdit.ts

#[derive(Default)]
pub struct MessageEditStore {}

rx::store!(pub fn message_edit() -> MessageEditStore = MessageEditStore::default(););
