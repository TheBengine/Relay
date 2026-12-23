// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageFocus.ts

#[derive(Default)]
pub struct MessageFocusStore {}

rx::store!(pub fn message_focus() -> MessageFocusStore = MessageFocusStore::default(););
