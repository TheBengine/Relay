// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerSpecialMention.ts

//! `@everyone` and `@here` become mentions once they are written.

use super::composer_history::discrete_merge;
use super::composer_markdown_highlight::node_wire_text;
use super::composer_offsets::{capture_selection_offsets, create_composer_insert_node, select_composer_range};
use super::nodes::composer_blockquote_line_node::get_composer_line_nodes;
use super::nodes::composer_mention_node::ComposerMentionNode;
use super::nodes::composer_plain_segment_node::plain_segment;
use super::nodes::syntax_marker_node::is_syntax_marker_node;
use super::special_mentions::{create_special_mention_payload, find_typed_special_mentions, SpecialMentionKind};
use super::textarea_segment_manager::MentionSegmentType;
use crate::core::commands::{off_all, Off};
use crate::core::editor::Editor;
use crate::core::node::{format, Key, ROOT};
use crate::core::update::{self, tag};
use crate::core::wide::{Wide, WideBuf};

pub const COMPOSER_RESCAN_TAG: &str = "composer-rescan";

struct SpecialMentionCandidate {
    node: Key,
    source_start: i32,
    display_start: i32,
    size: i32,
}

fn back_to_text(node: Key) {
    node.replace(Key::text(node.text_content()), false);
}

pub fn register_composer_special_mention(editor: &Editor, allowed: bool, plain_text: bool) -> Off {
    if !allowed {
        return off_all([
            editor.on_transform("composer-mention", |node| {
                let kind = node.with(|mention: &ComposerMentionNode| mention.mention_type);
                if kind == Some(MentionSegmentType::Special) {
                    back_to_text(node);
                }
            }),
            editor.on_transform("composer-plain-segment", |node| {
                let special = plain_segment(node).filter(|it| it.segment_type == MentionSegmentType::Special);
                if special.is_some_and(|it| SpecialMentionKind::parse(&it.segment_id).is_some()) {
                    back_to_text(node);
                }
            }),
        ]);
    }
    let weak = editor.downgrade();
    let off = editor.on_transform("root", move |_| {
        if weak.upgrade().is_some_and(|editor| !editor.is_composing()) {
            convert_special_mention(plain_text);
        }
    });
    let mut options = discrete_merge();
    options.tags.push(COMPOSER_RESCAN_TAG);
    editor.update_with(options, || ROOT.mark_dirty());
    off
}

/// What cannot be part of a typed mention counts as spaces.
fn source_text(node: Key) -> Wide {
    let wire = node_wire_text(node);
    if node.is_line_break() || is_syntax_marker_node(node) || (node.is_text() && node.is_simple_text()) {
        return wire;
    }
    std::iter::repeat_n(b' ' as u16, wire.units().len()).collect()
}

fn convert_special_mention(plain_text: bool) {
    let mut source = WideBuf::default();
    let mut display_length = 0;
    let mut candidates: Vec<SpecialMentionCandidate> = Vec::new();
    for (index, block) in ROOT.children().into_iter().enumerate() {
        if index > 0 {
            source.push_str("\n");
            display_length += 1;
        }
        for node in if block.is_element() { get_composer_line_nodes(block) } else { vec![block] } {
            let size = node.text_size();
            if node.is_text() && node.is_simple_text() && node.format() & format::CODE == 0 {
                let (source_start, display_start) = (source.len(), display_length);
                candidates.push(SpecialMentionCandidate { node, source_start, display_start, size });
            }
            source.push(&source_text(node));
            display_length += size;
        }
    }
    if candidates.is_empty() {
        return;
    }
    let selection = capture_selection_offsets();
    let is_typing = !update::has_tag(tag::PASTE) && !update::has_tag(COMPOSER_RESCAN_TAG);
    let caret = selection.filter(|selection| selection.is_collapsed() && is_typing).map(|selection| selection.anchor);
    let source_caret = caret.and_then(|caret| {
        let holds = |it: &&SpecialMentionCandidate| it.display_start <= caret && caret <= it.display_start + it.size;
        candidates.iter().rfind(holds).map(|it| caret - it.display_start + it.source_start)
    });
    for found in find_typed_special_mentions(&source.done(), source_caret) {
        let holds =
            |it: &&SpecialMentionCandidate| it.source_start <= found.start && found.end <= it.source_start + it.size;
        let Some(SpecialMentionCandidate { node, source_start, .. }) = candidates.iter().find(holds) else { continue };
        let parts = node.split_text(&[found.start - source_start, found.end - source_start]);
        let Some(part) = parts.get((found.start > *source_start) as usize) else { return };
        part.replace(create_composer_insert_node(&create_special_mention_payload(found.kind), plain_text), false);
        if let Some(selection) = selection {
            select_composer_range(selection.anchor, selection.focus);
        }
        if !update::has_tag(tag::HISTORY_MERGE) {
            update::add_tag(tag::HISTORY_PUSH);
        }
        return;
    }
}
