// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageRetryUtils.ts

use crate::emoji::sent_expression_usage::record_retried_expression_usage_when_sent;
use crate::messaging::message_commands::{self as commands, SendMessageParams};
use crate::messaging::tasks::Shared;
use crate::messaging::upload::cloud_upload;
use crate::Message;
use base::constants::channel_constants::message_states;
use base::wire::{self, Field};
use base::Id;

/// None when it cannot be sent again; else the message as the server took it, or None in that.
pub fn retry_failed_message(message: &Message) -> Option<Shared<Option<wire::Message>>> {
    let nonce = message.nonce.as_deref().and_then(Id::parse)?;
    let has_attachments = rx::untracked(|| cloud_upload().get_message_upload(nonce)).is_some();
    let optimistic = wire::Message {
        state: Field::Is(message_states::SENDING.into()),
        edited_timestamp: Field::Absent,
        reactions: Field::Is(Vec::new()),
        ..message.to_wire()
    };
    commands::retry_local(message.channel_id, message.id);
    commands::create_optimistic(message.channel_id, &optimistic);
    let sending = commands::send(
        message.channel_id,
        SendMessageParams {
            content: message.content.clone(),
            nonce,
            has_attachments,
            allowed_mentions: message.allowed_mentions.clone(),
            message_reference: message.message_reference.clone(),
            flags: Some(message.flags),
            favorite_meme_id: message.favorite_meme_id.clone(),
            stickers: message.sticker_items.to_vec(),
            poll: message.poll_request.clone(),
            tts: false,
        },
    );
    record_retried_expression_usage_when_sent(nonce, sending.clone());
    Some(sending)
}
