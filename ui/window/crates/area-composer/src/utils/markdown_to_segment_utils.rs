// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MarkdownToSegmentUtils.ts

use super::paste_segment_utils::segment_for_token;
use base::Id;
use editor::composer::markdown_spans::{analyze_composer_markdown, DEFAULT_COMPOSER_MARKDOWN_FLAGS};
use editor::composer::textarea_segment_manager::MentionSegment;
use editor::core::wide::{Wide, WideBuf};

/// A message as it stands in a text field: what is shown, and the chips in it.
pub fn convert_markdown_to_segments(
    markdown: &Wide,
    guild_id: Option<Id>,
    parser_flags: Option<u32>,
) -> (Wide, Vec<MentionSegment>) {
    let mut display = WideBuf::default();
    let mut segments = Vec::new();
    let mut cursor = 0;
    for token in analyze_composer_markdown(markdown, parser_flags.unwrap_or(DEFAULT_COMPOSER_MARKDOWN_FLAGS)).tokens.iter() {
        let Some((text, kind, id)) = segment_for_token(&token.node, guild_id).filter(|_| token.start >= cursor) else { continue };
        display.push(&markdown.slice(cursor, token.start));
        let start = display.len();
        let display_text = Wide::from(text);
        display.push(&display_text);
        segments.push(MentionSegment {
            kind,
            id: id.to_string().into(),
            display_text,
            actual_text: markdown.slice(token.start, token.end),
            start,
            end: display.len(),
        });
        cursor = token.end;
    }
    display.push(&markdown.tail(cursor));
    (display.done(), segments)
}
