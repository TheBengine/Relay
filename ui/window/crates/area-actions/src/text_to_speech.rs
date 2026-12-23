// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/utils/{TtsTextFormatter.ts,VoiceTtsUtils.tsx}

//! Messages read aloud: which ones, and what is said for them. The voice itself is `shared::tts`.

use base::constants::channel_constants::message_types;
use base::unicode_emojis::unicode_emojis;
use base::{texts, tr, wire, Id, Str};
use markdown::text::{format_timestamp, parse_markdown_content};
use markdown_ast::{child_nodes, EmojiKind, MarkdownContext, MentionKind, Node};
use shared::tts;
use state::live::{on_news, News};
use state::messaging::message_references::MessageReferenceState;
use state::messaging::system_message_utils;
use state::notification::notification::tts_notification_mode;
use state::user::nickname_utils::get_nickname;
use state::{
    channels, guilds, local_voice_state, message_references, notification, relationships, selected_channel, slots, user_guild_settings,
    users, Message,
};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use ui_base::accessibility::accessibility;
use view::prelude::*;

const MAX_RECENT_MESSAGES: usize = 10;

thread_local! {
    static RECENT: RefCell<VecDeque<Id>> = const { RefCell::new(VecDeque::new()) };
    /// Channel and message, of one that came by itself.
    static CURRENT: Cell<Option<(Id, Id)>> = const { Cell::new(None) };
}

fn user_name(id: Id, guild: Option<Id>) -> Option<Str> {
    users().get_user(id).map(|user| get_nickname(&user, guild, None))
}

fn mention(kind: &MentionKind, guild: Option<Id>) -> Str {
    match kind {
        MentionKind::User { id } => Id::parse(id).and_then(|id| user_name(id, guild)).unwrap_or_else(|| tr!("unknown user")),
        MentionKind::Role { id } => {
            let role = guild.and_then(|guild| guilds().get_guild(guild)).zip(Id::parse(id)).and_then(|(guild, id)| guild.role(id));
            role.map_or_else(|| tr!("unknown role"), |role| role.name.clone())
        }
        MentionKind::Channel { id } => {
            let channel = Id::parse(id).and_then(|id| channels().get_channel(id));
            channel.and_then(|channel| channel.name.clone()).unwrap_or_else(|| tr!("unknown channel"))
        }
        MentionKind::Command { name, subcommand_group, subcommand, .. } => {
            let parts = [Some(name), subcommand_group.as_ref(), subcommand.as_ref()];
            let name = parts.into_iter().flatten().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(" ");
            tr!("slash {commandName}", commandName = name)
        }
        MentionKind::Everyone => "@everyone".into(),
        MentionKind::Here => "@here".into(),
        MentionKind::GuildNavigation { .. } => Str::EMPTY,
    }
}

fn emoji(kind: &EmojiKind) -> String {
    match kind {
        EmojiKind::Custom { name, .. } => format!(" {} ", tr!("emoji {emojiName}", emojiName = name.clone())),
        EmojiKind::Standard { raw, name, .. } => {
            let name = unicode_emojis().surrogate_name(raw).unwrap_or(name);
            format!(" {} ", name.split("::").next().unwrap_or_default().replace('_', " "))
        }
    }
}

fn link(url: &str) -> String {
    let address = web::Url::new(url).ok().filter(|url| matches!(&*url.protocol(), "http:" | "https:"));
    address.map_or_else(|| url.to_owned(), |url| url.host())
}

fn say_all<'a>(nodes: impl IntoIterator<Item = &'a Node>, guild: Option<Id>, between: &str) -> String {
    nodes.into_iter().map(|node| say(node, guild)).collect::<Vec<_>>().join(between)
}

fn say(node: &Node, guild: Option<Id>) -> String {
    match node {
        Node::Text { content } | Node::InlineCode { content, .. } => content.clone(),
        Node::CodeBlock { .. } => format!(" {} ", tr!("code block")),
        Node::Spoiler { .. } => format!(" {} ", texts::HIDDEN_SPOILER),
        Node::Mention { kind, .. } => mention(kind, guild).to_string(),
        Node::Emoji { kind, .. } => emoji(kind),
        Node::Timestamp { timestamp, style, .. } => format_timestamp(*timestamp, *style),
        Node::Link { text: Some(text), .. } => say(text, guild),
        Node::Link { url, .. } => link(url),
        Node::List { items, .. } => {
            format!(" {} ", items.iter().map(|item| say_all(&item.children, guild, "")).collect::<Vec<_>>().join(" "))
        }
        Node::Table { .. } | Node::TableRow { .. } => format!(" {} ", say_all(child_nodes(node), guild, " ")),
        Node::Blockquote { .. } | Node::Heading { .. } | Node::Subtext { .. } | Node::Alert { .. } => {
            format!(" {} ", say_all(child_nodes(node), guild, ""))
        }
        _ => say_all(child_nodes(node), guild, ""),
    }
}

pub fn format_content_for_tts(content: &str, guild: Option<Id>) -> String {
    let nodes = parse_markdown_content(content, MarkdownContext::StandardWithJumbo);
    say_all(nodes.iter(), guild, "").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn format_message_for_tts(content: &str, author: Str, guild: Option<Id>, reply_author: Option<Str>) -> Str {
    let formatted = format_content_for_tts(content, guild);
    match reply_author {
        Some(reply_author) => tr!(
            "Replying to {replyAuthorName}, {authorName} said: {formatted}",
            replyAuthorName = reply_author,
            authorName = author,
            formatted = formatted
        ),
        None => tr!("{authorName} said: {formatted}", authorName = author, formatted = formatted),
    }
}

fn stop() {
    CURRENT.set(None);
    tts::stop();
}

/// `TtsUtils.speakMessage`
fn speak_message((content, guild): (Str, Option<Id>)) {
    if rx::untracked(tts::is_speaking) {
        return stop();
    }
    CURRENT.set(None);
    tts::speak(&rx::untracked(|| format_content_for_tts(&content, guild)), None, Callback::new(|_: bool| {}));
}

fn describe_non_text_content(message: &Message, author: Str) -> Option<Str> {
    if !message.sticker_items.is_empty() {
        Some(tr!("{authorName} sent a sticker", authorName = author))
    } else if !message.attachments.is_empty() {
        let count = message.attachments.len();
        Some(tr!("{count, plural, one {{authorName} sent an attachment} other {{authorName} sent # attachments}}", authorName = author, count = count))
    } else if !message.embeds.is_empty() {
        Some(tr!("{authorName} sent an embed", authorName = author))
    } else {
        None
    }
}

fn should_speak(message: &Message, tts: bool) -> bool {
    if dom::document().hidden() || local_voice_state().get_self_deaf() {
        return false;
    }
    let viewing = notification().is_viewing_channel(message.channel_id);
    if accessibility().enable_tts_command() && tts && viewing {
        return true;
    }
    if users().current_user_id() == Some(message.author.id) {
        return false;
    }
    match notification().tts_notification_mode() {
        tts_notification_mode::FOR_ALL_CHANNELS => true,
        tts_notification_mode::FOR_CURRENT_CHANNEL => viewing,
        _ => false,
    }
}

/// What is said for a message that came, if it is to be read aloud.
fn incoming_text(data: &wire::Message) -> Option<Str> {
    let message = Message::new(data);
    if !should_speak(&message, data.tts.or(false)) || !tts::is_supported() || RECENT.with_borrow(|all| all.contains(&message.id)) {
        return None;
    }
    let author_id = message.author.id;
    let channel = channels().get_channel(message.channel_id).filter(|_| !relationships().is_blocked(author_id))?;
    let guild = channel.guild_id;
    let settings = user_guild_settings();
    if settings.is_guild_or_channel_muted(guild, channel.id) || settings.is_parent_category_muted(guild, channel.id) {
        return None;
    }
    if !matches!(message.kind, message_types::DEFAULT | message_types::REPLY | message_types::CLIENT_SYSTEM) {
        return system_message_utils::stringify(&message);
    }
    let author = user_name(author_id, guild)?;
    if message.content.trim().is_empty() {
        return describe_non_text_content(&message, author);
    }
    let answered = message.message_reference.as_ref().and_then(|reference| {
        match message_references().get_message_reference(reference.channel_id, reference.message_id.cloned()?) {
            MessageReferenceState::Loaded(answered) => user_name(answered.author.id, guild),
            _ => None,
        }
    });
    Some(format_message_for_tts(&message.content, author, guild, answered))
}

fn hear(data: &wire::Message) {
    let Some(text) = rx::untracked(|| incoming_text(data)) else { return };
    RECENT.with_borrow_mut(|all| {
        all.push_front(data.id);
        all.truncate(MAX_RECENT_MESSAGES);
    });
    let this = (data.channel_id, data.id);
    CURRENT.set(Some(this));
    let ended = move |_: bool| {
        if CURRENT.get() == Some(this) {
            CURRENT.set(None);
        }
    };
    tts::speak(&text, None, Callback::new(ended));
}

fn forget_deleted(channel_id: Id, ids: &[Id]) {
    if CURRENT.get().is_some_and(|(channel, id)| channel == channel_id && ids.contains(&id)) {
        stop();
    }
}

pub fn register() {
    slots::SPEAK_TEXT.fill(speak_message);
    on_news(|news| match news {
        News::MessageCreated(data) => hear(data),
        News::MessagesDeleted { channel_id, ids } => forget_deleted(*channel_id, ids),
        _ => {}
    });
    // Reading ends with its channel, and when the window is put away.
    let leave = |channel: Option<Id>, _| {
        if CURRENT.get().is_some_and(|(current, _)| channel != Some(current)) {
            stop();
        }
    };
    rx::reaction(|| selected_channel().current_channel_id(), leave).forever();
    let hide = |_: web::Event| {
        if dom::document().hidden() {
            stop();
        }
    };
    Listener::new(&dom::document(), "visibilitychange", hide).forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_said_in_words() {
        let said = |text: &str| format_content_for_tts(text, None);
        assert_eq!(said("**Hi**  _you_\n> there"), "Hi you there");
        assert_eq!(said("look ||at it||"), "look spoiler");
        assert_eq!(said("```rs\nlet a = 1;\n```\nafter"), "code block after");
        assert_eq!(said("<:wave_hand:123456789012345678> ok"), "emoji wave_hand ok");
        assert_eq!(said("<@123456789012345678> [here](https://a.example/b)"), "unknown user here");
    }
}
