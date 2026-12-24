// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMessageSubmission.tsx

use super::use_slowmode::has_valid_rate_limit;
use crate::typing::rolling_typing_sender;
use base::constants::poll_constants::POLL_CHANNEL_TYPES;
use base::wire::{AllowedMentions, Field, PollRequest};
use base::{Id, Permissions, Str};
use state::component_bus as bus;
use state::emoji::sent_expression_usage::{record_expression_usage_when_sent, SentExpressions};
use state::messaging::draft_commands;
use state::messaging::message_commands::{self, SendMessageParams};
use state::messaging::message_request_utils::can_submit_message;
use state::messaging::message_submit_utils::{
    claim_message_attachments, create_optimistic_message, prepare_message_reference, MessageSubmitData,
};
use state::messaging::uploading_attachment::UploadingAttachment;
use state::messaging::tasks::Shared;
use state::slowmode::slowmode_commands::{self, PendingMessageSend};
use state::messaging::upload::cloud_upload::cloud_upload;
pub use state::slots::OutgoingMessage;
use state::{permission, polls_rollout, slots, slowmode, users, Channel, Message};
use std::rc::Rc;
use view::prelude::*;

/// Whether what the account began may still be finished: `accountOwnsActiveView`.
pub fn account_owns_active_view(account_key: Option<&str>) -> bool {
    rx::untracked(|| !host::account_work::is_suspended() && host::session::session().account_key().as_deref() == account_key)
}

/// Says how long to wait when it is.
fn is_blocked_by_slowmode(channel: &Channel) -> bool {
    if channel.guild_id.is_none() || !has_valid_rate_limit(channel) || permission().can(Permissions::BYPASS_SLOWMODE, channel) {
        return false;
    }
    let remaining = slowmode().get_slowmode_remaining(channel.id, channel.rate_limit_per_user);
    if remaining > 0.0 {
        slots::SLOWMODE_RATE_LIMITED.call((remaining / 1000.0).ceil());
    }
    remaining > 0.0
}

#[derive(Clone)]
pub struct MessageSubmission {
    pub account_key: Option<Str>,
    pub channel: Rc<Channel>,
    pub referenced_message: Option<Rc<Message>>,
    /// While replying: whether the other is told.
    pub reply_mentioning: Option<bool>,
}

type Sending = Shared<Option<base::wire::Message>>;

fn settle_pending_send(channel_id: Id, pending: PendingMessageSend, sending: Sending) {
    view::spawn(async move {
        match sending.wait().await {
            Some(sent) => {
                let sent_at = sent.timestamp.value().map_or_else(base::time::now, |at| at.ms());
                slowmode_commands::confirm_message_send(channel_id, sent_at, Some(pending));
            }
            None => slowmode_commands::discard_pending_message_send(channel_id, pending),
        }
    });
}

impl MessageSubmission {
    /// Whether it was sent.
    fn send(&self, outgoing: OutgoingMessage) -> bool {
        let OutgoingMessage { content, has_attachments, stickers, favorite_meme_id, tts, attachments, beside_the_draft } = outgoing;
        let channel_id = self.channel.id;
        let Some(current_user) = users().get_current_user() else { return false };
        if !account_owns_active_view(self.account_key.as_deref()) {
            return false;
        }
        let has_more_than_text = has_attachments
            || !stickers.is_empty()
            || favorite_meme_id.is_some()
            || !cloud_upload().get_textarea_attachments(channel_id).is_empty();
        if !beside_the_draft && !can_submit_message(&content, has_more_than_text) || is_blocked_by_slowmode(&self.channel) {
            return false;
        }
        let nonce = Id::at(base::time::now());
        if !message_commands::reserve_send(channel_id, nonce) {
            return false;
        }
        let reference = prepare_message_reference(channel_id, self.referenced_message.as_deref());
        rolling_typing_sender::handle_own_message_sent(channel_id);
        if !beside_the_draft {
            draft_commands::delete_draft(self.account_key.as_deref(), channel_id);
        }
        message_commands::stop_reply(channel_id);
        let attachments = if beside_the_draft {
            attachments
        } else {
            let claimed = claim_message_attachments(channel_id, nonce, &content, reference.clone(), self.reply_mentioning);
            let files: Vec<_> = claimed.iter().map(|file| (file.filename.clone(), file.file.size, None)).collect();
            UploadingAttachment::from_files(&files).into_iter().collect()
        };
        let has_attachments = has_attachments || !beside_the_draft && !attachments.is_empty();
        let data = MessageSubmitData {
            content: content.clone(),
            channel_id,
            nonce,
            current_user,
            referenced_message: self.referenced_message.clone(),
            reply_mentioning: self.reply_mentioning,
            poll: None,
        };
        let mut message = create_optimistic_message(&data, attachments);
        message.stickers = Field::Is(stickers.clone());
        if let Some(referenced) = &self.referenced_message {
            message.referenced_message = Field::Is(Box::new(referenced.to_wire()));
        }
        message_commands::create_optimistic(channel_id, &message);
        slowmode_commands::prepare_message_send(channel_id);
        let pending = slowmode_commands::record_pending_message_send(channel_id);
        let sticker_ids = stickers.iter().map(|sticker| sticker.id).collect();
        let replied_user = Field::Is(self.reply_mentioning.unwrap_or(true));
        let params = SendMessageParams {
            content: message.content.cloned().unwrap_or_default(),
            nonce,
            has_attachments,
            allowed_mentions: Some(AllowedMentions { replied_user, ..Default::default() }),
            message_reference: reference,
            flags: message.flags.value().copied(),
            favorite_meme_id: favorite_meme_id.map(|id| id.to_string().into()),
            stickers,
            poll: None,
            tts,
        };
        let sending = message_commands::send(channel_id, params);
        let sent = SentExpressions { content, sticker_ids, favorite_meme_id };
        record_expression_usage_when_sent(channel_id, sending.clone(), sent, Some(nonce));
        settle_pending_send(channel_id, pending, sending);
        bus::MESSAGE_SENT.dispatch(channel_id);
        true
    }

    /// Whether it was sent. What stands in the text box stays there.
    fn send_poll(&self, poll: PollRequest) -> bool {
        let channel_id = self.channel.id;
        let Some(current_user) = users().get_current_user() else { return false };
        if !account_owns_active_view(self.account_key.as_deref()) || is_blocked_by_slowmode(&self.channel) {
            return false;
        }
        let nonce = Id::at(base::time::now());
        if !message_commands::reserve_send(channel_id, nonce) {
            return false;
        }
        let reference = prepare_message_reference(channel_id, self.referenced_message.as_deref());
        message_commands::stop_reply(channel_id);
        let data = MessageSubmitData {
            content: Str::EMPTY,
            channel_id,
            nonce,
            current_user,
            referenced_message: self.referenced_message.clone(),
            reply_mentioning: self.reply_mentioning,
            poll: Some(poll.clone()),
        };
        let mut message = create_optimistic_message(&data, Vec::new());
        if let Some(referenced) = &self.referenced_message {
            message.referenced_message = Field::Is(Box::new(referenced.to_wire()));
        }
        message_commands::create_optimistic(channel_id, &message);
        slowmode_commands::prepare_message_send(channel_id);
        let pending = slowmode_commands::record_pending_message_send(channel_id);
        let replied_user = Field::Is(self.reply_mentioning.unwrap_or(true));
        let params = SendMessageParams {
            nonce,
            allowed_mentions: Some(AllowedMentions { replied_user, ..Default::default() }),
            message_reference: reference,
            flags: message.flags.value().copied(),
            poll: Some(poll),
            ..Default::default()
        };
        settle_pending_send(channel_id, pending, message_commands::send(channel_id, params));
        bus::MESSAGE_SENT.dispatch(channel_id);
        true
    }
}

pub fn use_message_submission(submission: MessageSubmission) -> Callback<OutgoingMessage, bool> {
    use_latest(move |outgoing: OutgoingMessage| rx::untracked(|| submission.send(outgoing)))
}

pub fn use_poll_submission(submission: MessageSubmission) -> Callback<PollRequest, bool> {
    use_latest(move |poll: PollRequest| rx::untracked(|| submission.send_poll(poll)))
}

/// `canCreatePolls` of `LexicalChannelTextareaContent.tsx`.
pub fn may_create_polls(channel: &Channel) -> bool {
    polls_rollout().is_active_in(channel.guild_id)
        && POLL_CHANNEL_TYPES.contains(&channel.kind)
        && !channel.is_personal_notes()
        && (channel.is_private() || permission().can(Permissions::SEND_POLLS, channel))
}
