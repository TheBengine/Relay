// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/utils/ThreadStarterSend.ts

use base::wire::{self, AllowedMentions, Field, MessageSticker};
use base::{Id, Permissions, Str};
use state::emoji::sent_expression_usage::{record_expression_usage_when_sent, SentExpressions};
use state::messaging::message_commands::{self, SendMessageParams};
use state::messaging::message_submit_utils::{create_optimistic_message, MessageSubmitData};
use state::{permission, thread_panel, users, Channel};
use view::prelude::*;

/// The first message of a thread or post that was just made.
#[derive(Clone, Default)]
pub struct ThreadStarter {
    pub content: Str,
    pub attachments: Vec<wire::Attachment>,
    pub has_attachments: bool,
    pub stickers: Vec<MessageSticker>,
    pub favorite_meme_id: Option<Id>,
}

pub fn send_thread_starter(thread: &Channel, nonce: Id, starter: ThreadStarter) {
    let Some(current_user) = rx::untracked(|| users().get_current_user()) else { return };
    if !message_commands::reserve_send(thread.id, nonce) {
        return;
    }
    let ThreadStarter { content, attachments, has_attachments, stickers, favorite_meme_id } = starter;
    let has_attachments = has_attachments || !attachments.is_empty();
    let data = MessageSubmitData {
        content: content.clone(),
        channel_id: thread.id,
        nonce,
        current_user,
        referenced_message: None,
        reply_mentioning: None,
        poll: None,
    };
    let mut message = create_optimistic_message(&data, attachments);
    message.stickers = Field::Is(stickers.clone());
    message_commands::create_optimistic(thread.id, &message);
    let sticker_ids = stickers.iter().map(|sticker| sticker.id).collect();
    let sending = message_commands::send(thread.id, SendMessageParams {
        content: message.content.cloned().unwrap_or_default(),
        nonce,
        has_attachments,
        allowed_mentions: Some(AllowedMentions { replied_user: Field::Is(true), ..Default::default() }),
        flags: message.flags.value().copied(),
        stickers,
        favorite_meme_id: favorite_meme_id.map(|id| id.to_string().into()),
        ..Default::default()
    });
    record_expression_usage_when_sent(thread.id, sending, SentExpressions { content, sticker_ids, favorite_meme_id }, Some(nonce));
}

pub fn use_thread_create_cooldown_seconds(parent: &Channel) -> u32 {
    let bypasses = permission().can(Permissions::BYPASS_SLOWMODE, parent);
    let until = if bypasses { 0.0 } else { thread_panel().get_create_cooldown_until(parent.id) };
    let now = use_state(base::time::now);
    use_effect(until, move || {
        (until > base::time::now()).then(|| Timer::every(1000, move || now.set(base::time::now())))
    });
    ((until - now.get()) / 1000.0).ceil().max(0.0) as u32
}
