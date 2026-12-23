// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagingMessages.ts

#[derive(Default)]
pub struct MessagingMessagesStore {}

rx::store!(pub fn messaging_messages() -> MessagingMessagesStore = MessagingMessagesStore::default(););
