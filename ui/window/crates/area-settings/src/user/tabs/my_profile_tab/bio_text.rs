// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MarkdownToSegmentUtils.ts and lexical/composer/ComposerInsertion.ts

use editor::composer::composer_handle::ComposerHandle;
use editor::composer::composer_insert_payload::ComposerInsertPayload;
use editor::composer::composer_offsets::ComposerInsertSpacing;
use editor::composer::markdown_spans::analyze_composer_markdown;
use editor::composer::textarea_segment_manager::{MentionSegment, MentionSegmentType};
use editor::core::wide::Wide;
use markdown_ast::{EmojiKind, MentionKind, Node};
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::emoji_utils::get_emoji_url;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::user::nickname_utils::format_user_tag_for_streamer_mode;
use state::{channels, emoji, users};
use view::Str;

fn segment_of(node: &Node) -> Option<(MentionSegmentType, String, String)> {
    match node {
        Node::Emoji { kind: EmojiKind::Custom { id, .. }, .. } => {
            let emoji = emoji().get_emoji_by_id(id.parse().ok()?)?;
            Some((MentionSegmentType::Emoji, id.to_string(), format!(":{}:", emoji.name)))
        }
        Node::Mention { kind: MentionKind::User { id }, .. } => {
            let user = users().get_user(id.parse().ok()?)?;
            Some((MentionSegmentType::User, id.to_string(), format!("@{}", format_user_tag_for_streamer_mode(&user))))
        }
        Node::Mention { kind: MentionKind::Channel { id }, .. } => {
            let name = channels().get_channel(id.parse().ok()?)?.name.clone().filter(|name| !name.is_empty())?;
            Some((MentionSegmentType::Channel, id.to_string(), format!("#{name}")))
        }
        _ => None,
    }
}

/// Markdown as the field shows it: names in place of the ids of people, channels and emojis.
pub fn markdown_to_segments(markdown: &str, flags: u32) -> (Wide, Vec<MentionSegment>) {
    let markdown = Wide::from(markdown);
    let (mut shown, mut at) = (Wide::from(""), 0);
    let mut segments = Vec::new();
    for token in analyze_composer_markdown(&markdown, flags).tokens.iter().filter(|token| token.start >= 0) {
        let Some((kind, id, display)) = segment_of(&token.node).filter(|_| token.start >= at) else { continue };
        shown = shown.concat(&markdown.slice(at, token.start));
        let (start, display_text) = (shown.len(), Wide::from(display));
        shown = shown.concat(&display_text);
        let actual_text = markdown.slice(token.start, token.end);
        segments.push(MentionSegment { kind, id: id.into(), display_text, actual_text, start, end: shown.len() });
        at = token.end;
    }
    (shown.concat(&markdown.tail(at)), segments)
}

fn payload_of(chosen: &FlatEmoji) -> ComposerInsertPayload {
    let wire = emoji().get_emoji_markdown(chosen);
    if let Some(id) = chosen.id {
        let display = Wide::from(format!(":{}:", chosen.name));
        return ComposerInsertPayload::CustomEmoji { emoji_id: id.to_string().into(), animated: chosen.animated, display, wire: wire.into() };
    }
    match get_skin_toned_surrogate(chosen) {
        "" => ComposerInsertPayload::Text { text: wire.into() },
        surrogate => ComposerInsertPayload::StandardEmoji {
            name: chosen.name.as_str().into(),
            surrogate: surrogate.into(),
            url: get_emoji_url(surrogate).map(|url: Str| url.as_str().into()),
            display: wire.into(),
        },
    }
}

/// Puts it at the cursor; `false` where the text would become longer than `max`.
pub fn insert_emoji(field: &ComposerHandle, chosen: &FlatEmoji, max: i32) -> bool {
    let text = field.projection();
    let end_of_text = text.display.len();
    let (start, end) = match field.selection() {
        Some(selection) => (selection.start.min(selection.end), selection.start.max(selection.end)),
        None => (end_of_text, end_of_text),
    };
    let payload = payload_of(chosen);
    let added = match &payload {
        ComposerInsertPayload::Text { text } => text.len(),
        ComposerInsertPayload::CustomEmoji { wire, .. } | ComposerInsertPayload::Mention { wire, .. } => wire.len(),
        ComposerInsertPayload::StandardEmoji { surrogate, .. } => surrogate.len(),
    };
    let needs_space = !text.display.at(end).is_some_and(editor::core::wide::is_space);
    if text.wire.len() - (end - start) + added + i32::from(needs_space) > max {
        return false;
    }
    field.replace_range(start, end, payload, ComposerInsertSpacing { leading: Some(false), trailing: Some(needs_space) });
    true
}
