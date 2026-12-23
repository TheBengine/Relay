// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageRequestUtils.ts

//! With EmoticonConversionUtils.ts, SilentMessagePrefix.ts, UrlSanitizationUtils.ts and
//! `hasVisibleContent` of packages/schema/src/primitives/MessageValidators.ts.

use crate::{chat_input_settings, slots, user_settings};
use base::constants::channel_constants::message_flags;
use base::unicode_emojis::unicode_emojis;
use base::wire::{AllowedMentions, Field, MessageReference, MessageSticker, PollRequest};
use base::{Id, Str};
use editor::composer::markdown_spans::{analyze_composer_markdown, is_inside_range, DEFAULT_COMPOSER_MARKDOWN_FLAGS};
pub use editor::composer::silent_message_prefix::parse_silent_message_prefix;
use editor::core::wide::{is_space, Wide};
use markdown_ast::{flags_for, MarkdownContext};
use serde::Serialize;

/// A file as the server is told of it. When editing, one that is there already has only its `id` and what changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ApiAttachmentMetadata {
    pub id: Str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upload_filename: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub title: Field<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub description: Field<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waveform: Option<Str>,
}
pub type ApiMessageEditAttachmentMetadata = ApiAttachmentMetadata;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct MessageCreateRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce: Option<Id>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<ApiAttachmentMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_reference: Option<MessageReference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub favorite_meme_id: Option<Str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sticker_ids: Vec<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poll: Option<PollRequest>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tts: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct MessageEditRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<ApiMessageEditAttachmentMetadata>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
}
/// The same, before its text is made ready.
pub type MessageEditPayload = MessageEditRequest;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MessageCreatePayload {
    pub content: Str,
    pub nonce: Option<Id>,
    pub attachments: Vec<ApiAttachmentMetadata>,
    pub allowed_mentions: Option<AllowedMentions>,
    pub message_reference: Option<MessageReference>,
    pub flags: Option<u32>,
    pub favorite_meme_id: Option<Str>,
    pub stickers: Vec<MessageSticker>,
    pub poll: Option<PollRequest>,
    pub tts: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NormalizedMessageContent {
    pub content: Str,
    pub flags: u32,
}

fn is_invisible_content_code_point(c: char) -> bool {
    matches!(u32::from(c),
        0 | 0xad | 0x34f | 0x61c | 0x115f | 0x1160 | 0x17b4 | 0x17b5 | 0x180e | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x2069
        | 0x2800 | 0x3164 | 0xfe00..=0xfe0f | 0xfeff | 0xffa0 | 0xe0100..=0xe01ef)
}

/// `hasVisibleMessageContent`
pub fn has_visible_message_content(value: &str) -> bool {
    let is_blank = |c: char| u16::try_from(u32::from(c)).is_ok_and(is_space);
    value.chars().any(|c| !is_blank(c) && !is_invisible_content_code_point(c))
}

fn without_silent_prefix(content: &str) -> Option<String> {
    let content = Wide::from(content);
    parse_silent_message_prefix(&content).map(|prefix| content.tail(prefix.end).text())
}

pub fn normalize_message_content(content: &str) -> NormalizedMessageContent {
    let silent = without_silent_prefix(content);
    let flags = if silent.is_some() { message_flags::SUPPRESS_NOTIFICATIONS } else { 0 };
    let converted = apply_outgoing_emoticon_conversion(silent.as_deref().unwrap_or(content));
    let sanitized = maybe_sanitize_outgoing_message(&converted);
    let content = if has_visible_message_content(&sanitized) { sanitized.into() } else { Str::EMPTY };
    NormalizedMessageContent { content, flags }
}

pub fn can_submit_message(content: &str, has_non_text_content: bool) -> bool {
    has_non_text_content || !normalize_message_content(content).content.is_empty()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ComposerSubmitSignals {
    pub input_disabled: bool,
    pub is_submission_blocked_by_slowmode: bool,
    pub is_over_character_limit: bool,
    pub has_message_content: bool,
    pub has_attachments: bool,
    pub has_pending_sticker: bool,
}

pub fn can_submit_composer_content(signals: ComposerSubmitSignals) -> bool {
    !(signals.input_disabled || signals.is_submission_blocked_by_slowmode || signals.is_over_character_limit)
        && (signals.has_message_content || signals.has_attachments || signals.has_pending_sticker)
}

pub fn get_composer_message_content(content: &str) -> Str {
    without_silent_prefix(content).unwrap_or_else(|| content.to_string()).into()
}

pub fn build_message_create_request(payload: MessageCreatePayload) -> MessageCreateRequest {
    let says_mentions = payload.message_reference.is_some() || should_include_allowed_mentions(payload.allowed_mentions.as_ref());
    MessageCreateRequest {
        content: Some(payload.content).filter(|content| has_visible_message_content(content)),
        nonce: payload.nonce,
        attachments: payload.attachments,
        allowed_mentions: payload.allowed_mentions.filter(|_| says_mentions),
        message_reference: payload.message_reference,
        flags: payload.flags,
        favorite_meme_id: payload.favorite_meme_id.filter(|id| !id.is_empty()),
        sticker_ids: payload.stickers.iter().map(|sticker| sticker.id).collect(),
        poll: payload.poll,
        tts: payload.tts,
    }
}

pub fn build_message_edit_request(payload: MessageEditPayload) -> MessageEditRequest {
    MessageEditRequest { content: payload.content.map(|content| apply_outgoing_emoticon_conversion(&content).into()), ..payload }
}

fn apply_outgoing_emoticon_conversion(content: &str) -> String {
    if rx::untracked(|| chat_input_settings().convert_emoticons()) {
        convert_emoticons_to_emoji(content)
    } else {
        content.to_string()
    }
}

/// Only what differs from the server's own `{replied_user: true}`.
fn should_include_allowed_mentions(allowed: Option<&AllowedMentions>) -> bool {
    allowed.is_some_and(|allowed| *allowed != AllowedMentions { replied_user: Field::Is(true), ..Default::default() })
}

/// `:)` and its like, where they stand alone outside of code and links.
pub fn convert_emoticons_to_emoji(content: &str) -> String {
    let wide = Wide::from(content);
    let analysis = analyze_composer_markdown(&wide, DEFAULT_COMPOSER_MARKDOWN_FLAGS);
    let (mut out, mut cursor) = (String::with_capacity(content.len()), 0);
    for range in analysis.text_ranges.iter() {
        let mut index = range.start;
        while index < range.end {
            let boundary = index == 0 || wide.at(index - 1).is_some_and(is_space);
            let found = (boundary && !is_inside_range(&analysis.links, index)).then(|| emoticon_at(&wide, index, range.end)).flatten();
            let Some((length, emoji)) = found else {
                index += 1;
                continue;
            };
            out.push_str(&wide.slice(cursor, index).text());
            out.push_str(emoji);
            index += length;
            cursor = index;
        }
    }
    out.push_str(&wide.tail(cursor).text());
    out
}

fn emoticon_at(content: &Wide, index: i32, end: i32) -> Option<(i32, &'static str)> {
    let emojis = unicode_emojis();
    let shortcut = emojis.emoticon_prefix(&content.slice(index, end).text())?;
    let length = shortcut.encode_utf16().count() as i32;
    if content.at(index + length).is_some_and(|next| next != u16::from(b' ')) {
        return None;
    }
    let emoji = emojis.surrogate_for_name(emojis.shortcut_name(shortcut)?)?;
    Some((length, emoji)).filter(|(_, emoji)| !emoji.is_empty())
}

/// Takes from links what only follows people, if the person wants that. The rules for it are the message area's
/// (`TrackingUrlSanitizer.ts`).
pub fn maybe_sanitize_outgoing_message(content: &str) -> String {
    if content.is_empty() || !rx::untracked(|| user_settings().get_sanitize_urls()) || !slots::SANITIZE_TRACKING_URL.is_filled() {
        return content.to_string();
    }
    sanitize_urls_in_content(content, |url| slots::SANITIZE_TRACKING_URL.call(url.to_string().into()).unwrap_or_else(|| url.to_string().into()))
}

fn sanitize_urls_in_content(content: &str, sanitize: impl Fn(&str) -> Str) -> String {
    let wide = Wide::from(content);
    let mut edits = Vec::new();
    for link in markdown_ast::analyze(content, flags_for(MarkdownContext::StandardWithJumbo)).links {
        let Some([start, end]) = link.span else { continue };
        let (start, end) = (start as i32, end as i32);
        let source = wide.slice(start, end).text();
        if !source.contains(&link.raw_url) {
            continue;
        }
        let sanitized = sanitize(&link.raw_url);
        if sanitized != link.raw_url {
            edits.push((start, end, source.replace(&link.raw_url, &sanitized)));
        }
    }
    edits.sort_by_key(|(start, end, _)| (*start, -*end));
    let (mut out, mut at) = (String::new(), 0);
    for (start, end, source) in edits {
        if start >= at {
            out.push_str(&wide.slice(at, start).text());
            out.push_str(&source);
            at = end;
        }
    }
    out.push_str(&wide.tail(at).text());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_silent_message() {
        let normalized = normalize_message_content("  @silent  hi");
        assert_eq!((&*normalized.content, normalized.flags), (" hi", message_flags::SUPPRESS_NOTIFICATIONS));
        assert_eq!(normalize_message_content("@silently hi").flags, 0);
        assert_eq!(normalize_message_content("\u{200b}\u{3000}\u{fe0f}\n").content, "");
        assert!(!can_submit_message("@silent ", false) && can_submit_message("", true));
        assert_eq!(get_composer_message_content("@silent"), "");
    }

    #[test]
    fn emoticons_that_stand_alone() {
        let smile = unicode_emojis().surrogate_for_name(unicode_emojis().shortcut_name(":)").unwrap()).unwrap();
        assert_eq!(convert_emoticons_to_emoji("å :) b:) :)\n`:)` :)"), format!("å {smile} b:) :)\n`:)` {smile}"));
    }

    #[test]
    fn links_are_cleaned_where_they_stand() {
        let clean = |url: &str| Str::from(url.split('?').next().unwrap_or_default().to_string());
        let text = "😀 https://a.example/x?utm=1 [b](https://b.example/?q=2) `https://c.example/?q`";
        assert_eq!(sanitize_urls_in_content(text, clean), "😀 https://a.example/x [b](https://b.example/) `https://c.example/?q`");
    }

    #[test]
    fn what_is_sent() {
        let payload = MessageCreatePayload {
            content: " ".into(),
            nonce: Some(Id(12)),
            allowed_mentions: Some(AllowedMentions { replied_user: Field::Is(true), ..Default::default() }),
            stickers: vec![MessageSticker { id: Id(7), ..Default::default() }],
            flags: Some(0),
            ..Default::default()
        };
        let sent = |payload| serde_json::to_value(build_message_create_request(payload)).unwrap();
        assert_eq!(sent(payload.clone()), json!({"nonce": "12", "sticker_ids": ["7"], "flags": 0}));
        let reference = MessageReference { message_id: Field::Is(Id(3)), channel_id: Id(4), r#type: Field::Is(0), ..Default::default() };
        let reply = MessageCreatePayload { content: "a".into(), message_reference: Some(reference), stickers: vec![], ..payload.clone() };
        assert_eq!(
            sent(reply),
            json!({"content": "a", "nonce": "12", "flags": 0, "allowed_mentions": {"replied_user": true},
                "message_reference": {"message_id": "3", "channel_id": "4", "type": 0}})
        );
        let quiet = AllowedMentions { replied_user: Field::Is(false), ..Default::default() };
        assert_eq!(sent(MessageCreatePayload { allowed_mentions: Some(quiet), ..payload })["allowed_mentions"], json!({"replied_user": false}));
    }
}
