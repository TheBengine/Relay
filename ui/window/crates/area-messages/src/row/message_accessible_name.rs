// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageAccessibleName.ts

use super::system_message_utils::stringify;
use base::text::{utf16_len, utf16_truncate};
use base::unicode_emojis::unicode_emojis;
use base::{texts, tr, wire, Str};
use markdown::text::plaintext::{render_ast_to_plaintext, PlaintextOptions};
use markdown_ast::Node;
use state::user::date_formatting::get_relative_date_string;
use state::user::nickname_utils::get_nickname;
use state::{channel_threads, messaging_messages, Channel, Message};

const MAX_SPOKEN_CONTENT_LENGTH: usize = 1000;

fn normalize_spoken_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_spoken_text(text: &str) -> String {
    let normalized = normalize_spoken_text(text);
    if utf16_len(&normalized) <= MAX_SPOKEN_CONTENT_LENGTH {
        return normalized;
    }
    format!("{}...", utf16_truncate(&normalized, MAX_SPOKEN_CONTENT_LENGTH - 3).trim_end())
}

fn describe_reply_context(message: &Message, channel: &Channel) -> Option<Str> {
    let reference = message.message_reference.as_ref().filter(|_| !message.is_crosspost_copy())?;
    let referenced = messaging_messages().get_message(reference.channel_id, reference.message_id.cloned()?)?;
    let author_name = get_nickname(&referenced.author, channel.guild_id, Some(channel.id));
    Some(tr!("replying to {authorName}", authorName = author_name))
}

fn there(text: Option<&Str>) -> Option<&Str> {
    text.filter(|text| !text.is_empty())
}

fn describe_accessories(message: &Message) -> Vec<Str> {
    let mut parts = Vec::new();
    if !message.attachments.is_empty() {
        let names = message.attachments.iter().map(|attachment| {
            normalize_spoken_text(there(attachment.description.value()).unwrap_or(&attachment.filename))
        });
        let file_names = names.collect::<Vec<_>>().join(", ");
        parts.push(tr!(
            "{count, plural, one {# attachment} other {# attachments}}: {fileNames}",
            count = message.attachments.len(),
            fileNames = file_names
        ));
    }
    if !message.sticker_items.is_empty() {
        let names = message.sticker_items.iter().map(|sticker| sticker.name.to_string()).collect::<Vec<_>>().join(", ");
        parts.push(tr!(
            "{count, plural, one {# sticker} other {# stickers}}: {stickerNames}",
            count = message.sticker_items.len(),
            stickerNames = names
        ));
    }
    let mut untitled_embeds = 0_usize;
    for embed in message.embeds.iter() {
        let author = || there(embed.author.value().map(|author| &author.name));
        let provider = || there(embed.provider.value().map(|provider| &provider.name));
        match there(embed.title.value()).or_else(author).or_else(provider) {
            Some(title) => parts.push(tr!("link preview: {title}", title = normalize_spoken_text(title))),
            None => untitled_embeds += 1,
        }
    }
    if untitled_embeds > 0 {
        parts.push(tr!("{count, plural, one {# link preview} other {# link previews}}", count = untitled_embeds));
    }
    parts
}

/// `getEmojiName` of ReactionUtils.ts
fn get_emoji_name(emoji: &wire::ReactionEmoji) -> String {
    if emoji.id.value().is_some() {
        return format!(":{}:", emoji.name);
    }
    let surrogate = unicode_emojis().normalize_name_to_surrogate(&emoji.name);
    unicode_emojis().surrogate_name(&surrogate).map_or(surrogate.clone(), str::to_owned)
}

fn describe_thread(message: &Message) -> Option<Str> {
    let thread = channel_threads().get_thread(message.id).filter(|thread| thread.parent_id == Some(message.channel_id))?;
    Some(tr!(
        "thread {threadName}, {messageCount}",
        threadName = thread.name.clone().unwrap_or_default(),
        messageCount = tr!(texts::MESSAGE_COUNT, count = thread.message_count())
    ))
}

/// What a screen reader says for a whole message.
pub fn build_message_accessible_name(message: &Message, channel: &Channel, author_name: &str, nodes: &[Node]) -> Str {
    let time = get_relative_date_string(message.timestamp);
    if message.is_system_message() {
        if let Some(text) = stringify(message) {
            return format!("{}, {time}", normalize_spoken_text(&text)).into();
        }
    }
    let mut header = author_name.to_owned();
    if let Some(reply) = describe_reply_context(message, channel) {
        header = if header.is_empty() { reply.to_string() } else { format!("{header}, {reply}") };
    }
    let content = truncate_spoken_text(&render_ast_to_plaintext(
        nodes,
        &PlaintextOptions {
            channel_id: Some(channel.id),
            hide_spoilers: true,
            hidden_spoiler_text: Some(texts::HIDDEN_SPOILER.into()),
            include_emoji_names: true,
            ..Default::default()
        },
    ));
    let accessories = describe_accessories(message);
    let mut spoken: Vec<Str> = Vec::new();
    if !content.is_empty() {
        spoken.push(content.into());
    } else if accessories.is_empty() {
        spoken.push(tr!("no text content"));
    }
    if message.edited_timestamp.is_some() {
        spoken.push(tr!("edited"));
    }
    spoken.extend(accessories);
    spoken.extend(message.reactions().iter().filter(|reaction| reaction.count > 0).map(|reaction| {
        tr!(
            "{emojiName}, {count, plural, one {# reaction} other {# reactions}}",
            emojiName = get_emoji_name(&reaction.emoji),
            count = reaction.count
        )
    }));
    spoken.extend(describe_thread(message));
    if message.pinned {
        spoken.push(tr!("pinned"));
    }
    let spoken = spoken.iter().map(|part| &**part).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
    format!("{header}, {time}: {spoken}").into()
}
