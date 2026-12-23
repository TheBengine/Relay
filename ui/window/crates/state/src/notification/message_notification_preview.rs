// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/MessageNotificationPreview.ts

use crate::messaging::messaging_message::Message;
use crate::messaging::poll_utils::read_poll_result;
use crate::messaging::system_message_utils;
use crate::slots::{PlaintextPreview, PLAINTEXT_PREVIEW};
use crate::user::locale_utils::get_current_locale;
use base::constants::channel_constants::message_types;
use base::wire::{Attachment, ChannelMention, Embed, MessageSnapshot, MessageSticker, Poll};
use base::{tr, Id, Str};
use std::rc::Rc;

struct MarkdownOptions {
    channel_id: Id,
    mention_channels: Rc<[ChannelMention]>,
    /// For reading aloud: without the signs that make words bold and so on.
    spoken: bool,
}

fn render_markdown_preview(content: &Str, options: &MarkdownOptions) -> Str {
    if content.is_empty() || !PLAINTEXT_PREVIEW.is_filled() {
        return content.clone();
    }
    PLAINTEXT_PREVIEW.call(PlaintextPreview {
        content: content.clone(),
        channel_id: options.channel_id,
        mention_channels: options.mention_channels.clone(),
        spoken: options.spoken,
    })
}

fn build_embed_notification_preview(embeds: &[Embed]) -> Str {
    let Some(embed) = embeds.first() else { return Str::default() };
    let there = |text: Option<&Str>| text.filter(|text| !text.is_empty()).cloned();
    match (there(embed.title.value()), there(embed.description.value())) {
        (Some(title), Some(description)) => format!("{title}: {description}").into(),
        (Some(text), None) | (None, Some(text)) => text,
        (None, None) => {
            let Some(field) = embed.fields.value().and_then(|fields| fields.first()) else { return Str::default() };
            let parts: Vec<&str> = [&*field.name, &*field.value].into_iter().filter(|part| !part.is_empty()).collect();
            parts.join(": ").into()
        }
    }
}

fn build_sticker_notification_preview(stickers: &[MessageSticker]) -> Str {
    let names: Vec<String> =
        stickers.iter().map(|sticker| sticker.name.trim().to_owned()).filter(|name| !name.is_empty()).collect();
    match (stickers, &names[..]) {
        ([], _) => Str::default(),
        ([_], []) => tr!("Sticker"),
        (_, []) => tr!("Stickers"),
        ([_], [name, ..]) => tr!("Sticker: {stickerName}", stickerName = name),
        _ => {
            let options = r#"{"style":"long","type":"conjunction"}"#;
            tr!("Stickers: {stickerNames}", stickerNames = base::time::list(names, &get_current_locale(), options))
        }
    }
}

fn build_message_content_fallback_preview(
    attachments: &[Attachment],
    embeds: &[Embed],
    stickers: &[MessageSticker],
    poll: Option<&Poll>,
) -> Str {
    if let Some(poll) = poll {
        return tr!("Poll: {question}", question = poll.question.text.clone());
    }
    if let Some(result) = read_poll_result(embeds) {
        return tr!("Poll closed: {question}", question = result.question);
    }
    let sticker = build_sticker_notification_preview(stickers);
    if !sticker.is_empty() {
        return sticker;
    }
    match attachments.first() {
        Some(attachment) => tr!("Attachment: {filename}", filename = attachment.filename.clone()),
        None => build_embed_notification_preview(embeds),
    }
}

fn build_snapshot_notification_preview(snapshot: &MessageSnapshot, mut options: MarkdownOptions) -> Str {
    if let Some(channels) = snapshot.mention_channels.value() {
        options.mention_channels = channels[..].into();
    }
    let text = render_markdown_preview(&snapshot.content, &options);
    if !text.is_empty() {
        return text;
    }
    let fallback = build_message_content_fallback_preview(
        snapshot.attachments.value().map_or(&[], |list| list),
        snapshot.embeds.value().map_or(&[], |list| list),
        snapshot.stickers.value().map_or(&[], |list| list),
        None,
    );
    if fallback.is_empty() {
        tr!("Forwarded a message")
    } else {
        fallback
    }
}

pub fn build_message_notification_body(message: &Message, spoken: bool) -> Str {
    use message_types::{CLIENT_SYSTEM, DEFAULT, REPLY};
    let options =
        MarkdownOptions { channel_id: message.channel_id, mention_channels: message.mention_channels.clone(), spoken };
    let body = match message.kind {
        DEFAULT | REPLY | CLIENT_SYSTEM => render_markdown_preview(&message.content, &options),
        _ => system_message_utils::stringify(message).unwrap_or_default(),
    };
    if !body.is_empty() {
        return body;
    }
    let fallback = build_message_content_fallback_preview(
        &message.attachments,
        &message.embeds,
        &message.sticker_items,
        message.poll.as_deref(),
    );
    if !fallback.is_empty() {
        return fallback;
    }
    let snapshot = message.message_snapshots.as_ref().and_then(|snapshots| snapshots.first());
    snapshot.map(|snapshot| build_snapshot_notification_preview(snapshot, options)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire;

    fn body(json: &str) -> Str {
        let message: wire::Message = serde_json::from_str(json).unwrap();
        build_message_notification_body(&Message::new(&message), false)
    }
    fn with(rest: &str) -> Str {
        body(&format!(
            r#"{{"id":"1","channel_id":"2","type":0,"content":"","timestamp":"2026-12-23T00:00:00Z",
                "author":{{"id":"3","username":"bo","discriminator":"0001"}}{rest}}}"#
        ))
    }

    #[test]
    fn says_what_a_message_without_words_holds() {
        assert_eq!(&*with(""), "");
        assert_eq!(&*with(r#","stickers":[{"id":"5","name":" Cat ","animated":false}]"#), "Sticker: Cat");
        assert_eq!(&*with(r#","stickers":[{"id":"5","name":" ","animated":false}]"#), "Sticker");
        assert_eq!(&*with(r#","embeds":[{"type":"rich","title":"A","description":"B"}]"#), "A: B");
        assert_eq!(&*with(r#","embeds":[{"type":"rich","fields":[{"name":"A","value":"","inline":false}]}]"#), "A");
        let ended = r#","embeds":[{"type":"poll_result","fields":[{"name":"poll_question_text","value":"Tea?","inline":false}]}]"#;
        assert_eq!(&*with(ended), "Poll closed: Tea?");
        let forwarded = |content: &str| {
            with(&format!(
                r#","message_snapshots":[{{"type":0,"content":"{content}","timestamp":"2026-12-23T00:00:00Z"}}]"#
            ))
        };
        assert_eq!((&*forwarded("hey"), &*forwarded("")), ("hey", "Forwarded a message"));
    }
}
