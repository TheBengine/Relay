// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageSubmitUtils.ts

use crate::messaging::composer_key::ComposerKey;
use crate::messaging::message_request_utils::normalize_message_content;
use crate::messaging::upload::cloud_upload::MessageUploadMetadata;
use crate::messaging::upload::{cloud_upload, CloudAttachment};
use crate::{Message, User};
use base::constants::channel_constants::{message_states, message_types};
use base::constants::poll_constants::{poll_layout_types, POLL_DEFAULT_DURATION_HOURS};
use base::wire::{self, AllowedMentions, Field, MessageReference, PollRequest, When};
use base::{Id, Str};
use std::rc::Rc;

const HOUR_MS: f64 = 3_600_000.0;

pub struct MessageSubmitData {
    pub content: Str,
    pub channel_id: Id,
    pub nonce: Id,
    pub current_user: Rc<User>,
    pub referenced_message: Option<Rc<Message>>,
    pub reply_mentioning: Option<bool>,
    pub poll: Option<PollRequest>,
}

fn build_optimistic_poll(request: &PollRequest) -> wire::Poll {
    let answer = |(index, answer): (usize, &wire::PollAnswer)| {
        let emoji = answer.poll_media.emoji.value().filter(|emoji| !emoji.name.is_empty());
        let emoji = emoji.map(|emoji| wire::ReactionEmoji {
            id: emoji.id.value().map_or(Field::Null, |id| Field::Is(*id)),
            name: emoji.name.clone(),
            animated: Field::Is(emoji.animated.or(false)),
            ..Default::default()
        });
        wire::PollAnswer {
            answer_id: Field::Is(index as u32 + 1),
            poll_media: wire::PollMedia { text: answer.poll_media.text.clone(), emoji: emoji.map_or(Field::Absent, Field::Is) },
        }
    };
    let hours = request.duration.or(POLL_DEFAULT_DURATION_HOURS as u32);
    wire::Poll {
        question: request.question.clone(),
        answers: request.answers.iter().enumerate().map(answer).collect(),
        expiry: When::from_ms(base::time::now() + f64::from(hours) * HOUR_MS),
        allow_multiselect: request.allow_multiselect.or(false),
        anonymous_voting: request.anonymous_voting.or(false),
        layout_type: request.layout_type.or(poll_layout_types::DEFAULT),
        results: Field::Absent,
    }
}

/// The message as it stands in the channel until the server's own comes; both carry the nonce.
pub fn create_optimistic_message(data: &MessageSubmitData, attachments: Vec<wire::Attachment>) -> wire::Message {
    let normalized = normalize_message_content(&data.content);
    let referenced = data.referenced_message.as_deref();
    let mentioned = referenced.filter(|_| data.reply_mentioning == Some(true)).map(|message| message.author.to_wire());
    wire::Message {
        id: data.nonce,
        channel_id: data.channel_id,
        author: Field::Is(data.current_user.to_wire()),
        r#type: Field::Is(if referenced.is_some() { message_types::REPLY } else { message_types::DEFAULT }),
        flags: Field::Is(normalized.flags),
        pinned: Field::Is(false),
        mention_everyone: Field::Is(false),
        content: Field::Is(normalized.content),
        timestamp: Field::Is(When::from_ms(base::time::now())),
        mentions: Field::Is(mentioned.into_iter().collect()),
        message_reference: prepare_message_reference(data.channel_id, referenced).map_or(Field::Absent, Field::Is),
        state: Field::Is(message_states::SENDING.into()),
        nonce: Field::Is(data.nonce.to_string().into()),
        attachments: Field::Is(attachments),
        poll: data.poll.as_ref().map_or(Field::Absent, |poll| Field::Is(build_optimistic_poll(poll))),
        allowed_mentions: referenced.map_or(Field::Absent, |_| Field::Is(replied_user(data.reply_mentioning))),
        poll_request: data.poll.clone().map_or(Field::Absent, Field::Is),
        ..Default::default()
    }
}

fn replied_user(mentioning: Option<bool>) -> AllowedMentions {
    AllowedMentions { replied_user: Field::Is(mentioning.unwrap_or(true)), ..Default::default() }
}

pub fn prepare_message_reference(channel_id: Id, referenced_message: Option<&Message>) -> Option<MessageReference> {
    let message_id = Field::Is(referenced_message?.id);
    Some(MessageReference { channel_id, message_id, r#type: Field::Is(0), ..Default::default() })
}

pub fn claim_message_attachments(
    channel_id: impl Into<ComposerKey>,
    nonce: Id,
    content: &str,
    message_reference: Option<MessageReference>,
    reply_mentioning: Option<bool>,
) -> Rc<[Rc<CloudAttachment>]> {
    let normalized = normalize_message_content(content);
    let metadata = MessageUploadMetadata {
        content: Some(normalized.content),
        message_reference: message_reference.filter(|reference| reference.message_id.value().is_some()),
        allowed_mentions: Some(replied_user(reply_mentioning)),
        flags: Some(normalized.flags),
    };
    cloud_upload().claim_attachments_for_message(channel_id, nonce, None, metadata)
}
