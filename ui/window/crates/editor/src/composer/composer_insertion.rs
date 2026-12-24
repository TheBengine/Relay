// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerInsertion.ts

//! Putting something into the field from outside: a picked mention, an emoji, a file name.

use super::composer_handle::{ComposerHandle, ComposerSelectionRange};
use super::composer_insert_payload::ComposerInsertPayload;
use super::composer_offsets::ComposerInsertSpacing;
use super::reaction_shorthand_utils::is_reaction_shorthand_prefix;
use super::textarea_segment_manager::{MentionSegment, MentionSegmentType, TextareaSegmentManager};
use crate::core::wide::{is_space, Wide};
use std::rc::Rc;

struct ComposerReplacementPlan {
    start: i32,
    end: i32,
    spacing: ComposerInsertSpacing,
    wire: Wide,
}

/// Longer than `max_wire_length` nothing is inserted and `on_exceed_max_length` is told.
#[derive(Default)]
pub struct ComposerReplacementLimit<'a> {
    pub max_wire_length: Option<i32>,
    pub on_exceed_max_length: Option<&'a dyn Fn()>,
}

fn normalize_selection(display: &Wide, selection: Option<ComposerSelectionRange>) -> ComposerSelectionRange {
    let length = display.len();
    let (start, end) = selection.map_or((length, length), |it| (it.start.min(it.end), it.start.max(it.end)));
    ComposerSelectionRange { start: start.clamp(0, length), end: end.clamp(0, length) }
}

fn payload_segment(payload: &ComposerInsertPayload) -> Option<(MentionSegmentType, Rc<str>, Wide, Wide)> {
    match payload.clone() {
        ComposerInsertPayload::Mention { mention_type, id, display, wire } => Some((mention_type, id, display, wire)),
        ComposerInsertPayload::CustomEmoji { emoji_id, display, wire, .. } => {
            Some((MentionSegmentType::Emoji, emoji_id, display, wire))
        }
        ComposerInsertPayload::StandardEmoji { surrogate, display, .. } => {
            Some((MentionSegmentType::Emoji, surrogate.text().into(), display, surrogate))
        }
        ComposerInsertPayload::Text { .. } => None,
    }
}

fn create_composer_replacement_plan(
    display: &Wide,
    segments: Vec<MentionSegment>,
    selection: Option<ComposerSelectionRange>,
    payload: &ComposerInsertPayload,
    spacing: ComposerInsertSpacing,
) -> ComposerReplacementPlan {
    let ComposerSelectionRange { start, end } = normalize_selection(display, selection);
    let leading = spacing.leading.unwrap_or(false);
    let trailing = spacing.trailing.unwrap_or(!matches!(payload, ComposerInsertPayload::Text { .. }));
    let mut manager = TextareaSegmentManager::default();
    manager.set_segments(segments);
    manager.update_segments_for_text_change(start, end, leading as i32);
    let mut next = display.splice(start, end - start, &(if leading { " " } else { "" }).into());
    let position = start + leading as i32;
    let length = match (payload_segment(payload), payload) {
        (Some((kind, id, shown, wire)), _) => {
            next = manager.insert_segment(&next, position, &shown, &wire, kind, id);
            shown.len()
        }
        (None, ComposerInsertPayload::Text { text }) => {
            manager.update_segments_for_text_change(position, position, text.len());
            next = next.splice(position, 0, text);
            text.len()
        }
        _ => 0,
    };
    let position = position + length;
    manager.update_segments_for_text_change(position, position, trailing as i32);
    next = next.splice(position, 0, &(if trailing { " " } else { "" }).into());
    let spacing = ComposerInsertSpacing { leading: Some(leading), trailing: Some(trailing) };
    ComposerReplacementPlan { start, end, spacing, wire: manager.display_to_actual(&next) }
}

pub fn apply_composer_replacement(
    handle: &ComposerHandle,
    selection: Option<ComposerSelectionRange>,
    payload: ComposerInsertPayload,
    spacing: ComposerInsertSpacing,
    limit: &ComposerReplacementLimit<'_>,
) -> bool {
    let value = handle.projection();
    let plan = create_composer_replacement_plan(&value.display, value.segments, selection, &payload, spacing);
    if limit.max_wire_length.is_some_and(|longest| plan.wire.len() > longest) {
        if let Some(tell) = limit.on_exceed_max_length {
            tell();
        }
        return false;
    }
    handle.replace_range(plan.start, plan.end, payload, plan.spacing);
    true
}

/// `emoji` is what `createComposerEmojiPayload` answers. `reaction_name`, where a message of
/// `+:name:` is a reaction, is the name that is written there instead.
pub fn insert_composer_emoji(
    handle: &ComposerHandle,
    emoji: ComposerInsertPayload,
    reaction_name: Option<&str>,
    limit: &ComposerReplacementLimit<'_>,
) -> bool {
    let display = handle.projection().display;
    let selection = normalize_selection(&display, handle.selection());
    let is_shorthand = || is_reaction_shorthand_prefix(&display.head(selection.start), &display.tail(selection.end));
    let payload = match reaction_name.filter(|_| is_shorthand()) {
        Some(name) => ComposerInsertPayload::Text { text: format!(":{name}:").into() },
        None => emoji,
    };
    let trailing = !display.at(selection.end).is_some_and(is_space);
    let spacing = ComposerInsertSpacing { leading: Some(false), trailing: Some(trailing) };
    apply_composer_replacement(handle, Some(selection), payload, spacing, limit)
}
