// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageEditContentUtils.ts

//! And what `UserMessage.tsx` does with an edited text.

use base::{Id, Str};
use editor::composer::blockquote_lines::drop_trailing_empty_blockquote_lines;
use editor::composer::markdown_spans::DEFAULT_COMPOSER_MARKDOWN_FLAGS;
use markdown::text::refs::parse_message_markdown_refs;
use markdown_ast::EmojiKind;
use state::messaging::message_commands;
use state::messaging::message_request_utils::ApiMessageEditAttachmentMetadata;
use state::messaging::system_message::create_system_message;
use state::slots;
use state::{advanced_settings, message_edit, Channel, Message};
use std::rc::Rc;
use view::Callback;

fn is_attachment_only_message(message: &Message) -> bool {
    message.content.is_empty() && !message.attachments.is_empty()
}

fn can_submit_empty_message_edit(message: &Message) -> bool {
    advanced_settings().keep_attachments_on_empty_message_edit() && !message.attachments.is_empty()
}

fn build_existing_attachment_edit_references(message: &Message) -> Vec<ApiMessageEditAttachmentMetadata> {
    let known = |id: Id| ApiMessageEditAttachmentMetadata { id: id.to_string().into(), ..Default::default() };
    message.attachments.iter().map(|attachment| known(attachment.id)).collect()
}

/// Is there a custom emoji in it that may not be used here? Says why in the channel.
fn has_locked_emoji(content: &str, channel: &Rc<Channel>) -> bool {
    for kind in parse_message_markdown_refs(content).emojis {
        let EmojiKind::Custom { id, .. } = kind else { continue };
        let Some(reason) = Id::parse(&id).and_then(|id| slots::EMOJI_LOCK.call((id, channel.clone()))) else { continue };
        if let Some(reason) = reason {
            message_commands::create_optimistic(channel.id, &create_system_message(channel.id, reason));
        }
        return true;
    }
    false
}

fn finish_editing(channel_id: Id, message_id: Id) {
    message_edit().clear_draft_content(message_id);
    message_commands::stop_edit(channel_id);
}

fn send(message: &Rc<Message>, channel_id: Id, content: Str, attachments: Option<Vec<ApiMessageEditAttachmentMetadata>>) {
    let edited = message.clone();
    let submit = move || {
        finish_editing(channel_id, edited.id);
        let (id, mentions) = (edited.id, edited.allowed_mentions.clone());
        let (content, attachments) = (content.clone(), attachments.clone());
        view::spawn(async move {
            message_commands::edit(channel_id, id, Some(content), None, mentions, attachments).await;
        });
    };
    message_commands::confirm_published_message_edit(message, Rc::new(submit));
}

/// `onSubmit` of the text field a message is edited in. Nothing left of the text asks whether to delete it.
pub fn submit_edit(message: &Rc<Message>, channel: &Rc<Channel>, content: &str, handle_delete: &Callback<bool>) {
    if message.message_snapshots.is_some() {
        return;
    }
    let content = drop_trailing_empty_blockquote_lines(&content.into(), DEFAULT_COMPOSER_MARKDOWN_FLAGS).trim().to_string();
    if content.is_empty() {
        if is_attachment_only_message(message) {
            finish_editing(channel.id, message.id);
        } else if rx::untracked(|| can_submit_empty_message_edit(message)) {
            send(message, channel.id, Str::EMPTY, Some(build_existing_attachment_edit_references(message)));
        } else {
            handle_delete.call(false);
        }
        return;
    }
    if !has_locked_emoji(&content, channel) {
        send(message, channel.id, content.into(), None);
    }
}
