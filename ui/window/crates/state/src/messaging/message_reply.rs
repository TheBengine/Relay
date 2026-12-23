// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageReply.ts

#[derive(Default)]
pub struct MessageReplyStore {}

rx::store!(pub fn message_reply() -> MessageReplyStore = MessageReplyStore::default(););
