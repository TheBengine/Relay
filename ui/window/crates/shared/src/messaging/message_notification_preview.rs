// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/MessageNotificationPreview.ts

//! A message in one line, for notifications and to be read aloud. `buildWireMessageNotificationBody`, for messages of
//! other accounts, is left out.

use base::constants::channel_constants::message_types;
use base::wire::{Attachment, ChannelMention, Embed, Field, MessageSticker, Poll};
use base::{tr, Id, Str};
use markdown::text::plaintext::{parse_and_render_to_plaintext, PlaintextOptions};
use markdown_ast::js::trim;
use markdown_ast::{flags_for, MarkdownContext};
use state::user::locale_utils::get_current_locale;
use state::{slots, Message};
use std::rc::Rc;

fn render_markdown_preview(content: &str, channel_id: Id, mentions: Rc<[ChannelMention]>, spoken: bool) -> Str {
    if content.is_empty() {
        return Str::EMPTY;
    }
    let options = PlaintextOptions {
        channel_id: Some(channel_id),
        preserve_markdown: !spoken,
        hide_spoilers: true,
        hidden_spoiler_text: spoken.then(|| tr!("spoiler")),
        mention_channels: Some(mentions),
        ..PlaintextOptions::default()
    };
    parse_and_render_to_plaintext(content, flags_for(MarkdownContext::StandardWithoutJumbo), &options).into()
}

fn poll_preview(poll: Option<&Poll>, embeds: &[Embed]) -> Option<Str> {
    if let Some(poll) = poll {
        return Some(tr!("Poll: {question}", question = poll.question.text.clone()));
    }
    let result = embeds.iter().find(|embed| &*embed.r#type == "poll_result")?;
    let fields = result.fields.value()?;
    let question = fields.iter().rfind(|field| &*field.name == "poll_question_text");
    Some(tr!("Poll closed: {question}", question = question.map(|field| field.value.clone()).unwrap_or_default()))
}

fn sticker_preview(stickers: &[MessageSticker]) -> Option<Str> {
    let names: Vec<String> =
        stickers.iter().map(|sticker| trim(&sticker.name).to_owned()).filter(|name| !name.is_empty()).collect();
    match (stickers.len(), names.first()) {
        (0, _) => None,
        (1, None) => Some(tr!("Sticker")),
        (_, None) => Some(tr!("Stickers")),
        (1, Some(name)) => Some(tr!("Sticker: {sticker_name}", sticker_name = name.clone())),
        _ => {
            let names = base::time::list(names, &get_current_locale(), r#"{"style":"long","type":"conjunction"}"#);
            Some(tr!("Stickers: {sticker_names}", sticker_names = names))
        }
    }
}

fn embed_preview(embeds: &[Embed]) -> Option<Str> {
    let embed = embeds.first()?;
    let filled = |field: &Field<Str>| field.value().filter(|text| !text.is_empty()).cloned();
    match (filled(&embed.title), filled(&embed.description)) {
        (Some(title), Some(description)) => Some(format!("{title}: {description}").into()),
        (title, description) => description.or(title).or_else(|| {
            let field = embed.fields.value()?.first()?;
            let parts: Vec<&str> = [&*field.name, &*field.value].into_iter().filter(|part| !part.is_empty()).collect();
            Some(parts.join(": ").into())
        }),
    }
}

fn fallback(poll: Option<&Poll>, stickers: &[MessageSticker], attachments: &[Attachment], embeds: &[Embed]) -> Option<Str> {
    let attachment = || Some(tr!("Attachment: {filename}", filename = attachments.first()?.filename.clone()));
    poll_preview(poll, embeds)
        .or_else(|| sticker_preview(stickers))
        .or_else(attachment)
        .or_else(|| embed_preview(embeds))
        .filter(|text| !text.is_empty())
}

pub fn build_message_notification_body(message: &Rc<Message>, spoken: bool) -> Str {
    let render = |content: &str, mentions| render_markdown_preview(content, message.channel_id, mentions, spoken);
    let is_user_type = [message_types::DEFAULT, message_types::REPLY, message_types::CLIENT_SYSTEM].contains(&message.kind);
    let body = if is_user_type {
        render(&message.content, message.mention_channels.clone())
    } else {
        slots::SYSTEM_MESSAGE_TEXT.call(message.clone()).unwrap_or_default()
    };
    if !body.is_empty() {
        return body;
    }
    if let Some(text) = fallback(message.poll.as_deref(), &message.sticker_items, &message.attachments, &message.embeds) {
        return text;
    }
    let Some(snapshot) = message.message_snapshots.as_ref().and_then(|all| all.first()) else { return Str::EMPTY };
    let mentions = snapshot.mention_channels.value().map(|own| own.as_slice().into());
    let text = render(&snapshot.content, mentions.unwrap_or_else(|| message.mention_channels.clone()));
    if !text.is_empty() {
        return text;
    }
    let list = |stickers: &Field<Vec<MessageSticker>>| stickers.value().cloned().unwrap_or_default();
    let attachments = snapshot.attachments.value().map_or(&[][..], Vec::as_slice);
    let embeds = snapshot.embeds.value().map_or(&[][..], Vec::as_slice);
    fallback(None, &list(&snapshot.stickers), attachments, embeds).unwrap_or_else(|| tr!("Forwarded a message"))
}
