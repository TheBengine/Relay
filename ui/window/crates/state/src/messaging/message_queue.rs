// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageQueue.tsx

#[derive(Default)]
pub struct MessageQueueStore {}

rx::store!(pub fn message_queue() -> MessageQueueStore = MessageQueueStore::default(););
