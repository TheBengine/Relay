// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagingMessages.ts

// STUB, for the channel cluster.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingJumpDispatch {
    pub message_id: base::Id,
    pub flash: Option<bool>,
    pub offset: Option<f64>,
    pub return_to_message_id: Option<base::Id>,
    pub return_channel_id: Option<base::Id>,
    pub return_guild_id: Option<base::Id>,
    pub jump_type: Option<&'static str>,
}

#[derive(Default)]
pub struct MessagingMessagesStore {}

rx::store!(pub fn messaging_messages() -> MessagingMessagesStore = MessagingMessagesStore::default(););
