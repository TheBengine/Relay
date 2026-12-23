// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerEmojiShortcode.ts

//! `:smile:` and emoji of the keyboard become pictures once they are written.

use super::composer_markdown_highlight::paragraph_source_position;
use super::composer_offsets::{
    capture_selection_offsets, create_composer_insert_node, get_composer_node_display_start, select_composer_range,
    ComposerSelectionOffsets,
};
use super::composer_insert_payload::ComposerInsertPayload;
use super::markdown_spans::is_inside_markdown_code;
use super::nodes::composer_blockquote_line_node::is_composer_blockquote_line_node;
use super::nodes::composer_standard_emoji_node::ComposerStandardEmojiNode;
use super::reaction_shorthand_utils::is_reaction_shorthand_text;
use super::typed_emoji_match::{
    find_typed_emoji_shortcode, read_typed_emoji_source, TypedEmojiMatch, TypedEmojiSource,
};
use crate::core::commands::Off;
use crate::core::editor::Editor;
use crate::core::node::{format, Key, ROOT};
use crate::core::wide::Wide;
use base::unicode_emojis::{unicode_emojis, UnicodeEmojis};

/// `resolveTypedEmoji`: what a name stands for, an emoji of the standard or one of a community.
pub type ComposerEmojiResolver = view::Callback<String, Option<ComposerInsertPayload>>;

pub fn register_composer_emoji_shortcode(
    editor: &Editor,
    resolve: impl Fn(&Wide) -> Option<ComposerInsertPayload> + 'static,
    parser_flags: u32,
) -> Off {
    let weak = editor.downgrade();
    editor.on_transform("text", move |node| {
        if weak.upgrade().is_some_and(|editor| !editor.is_composing()) {
            convert_emoji_shortcode(node, &resolve, parser_flags);
        }
    })
}

/// Each emoji in the text with its place in UTF-16; some have no name.
fn unicode_matches(text: &Wide) -> Vec<TypedEmojiMatch> {
    if text.units().iter().all(|unit| *unit < 0x80) {
        return Vec::new();
    }
    let text = text.text();
    let units = |end: usize| text[..end].encode_utf16().count() as i32;
    let found = unicode_emojis().match_surrogates(&text, 0).into_iter();
    // The first half of two flag letters is left to the pair.
    let whole = found.filter(|it| !UnicodeEmojis::is_inside_regional_indicator_pair(&text, it.end));
    let place = |name: Option<&str>, start, end| TypedEmojiMatch { start, end, name: name.unwrap_or("").into() };
    whole.map(|it| place(it.name, units(it.start), units(it.end))).collect()
}

struct NodeEmojiSource {
    typed: TypedEmojiSource,
    offset: i32,
    length: i32,
    unicode: Vec<TypedEmojiMatch>,
}
struct EmojiToken {
    found: TypedEmojiMatch,
    surrogate: bool,
}
impl NodeEmojiSource {
    fn next_shortcode(&self, start: i32) -> Option<TypedEmojiMatch> {
        let found = find_typed_emoji_shortcode(&self.typed, self.offset + start)?;
        let (start, end) = (found.start - self.offset, found.end - self.offset);
        (end <= self.length).then_some(TypedEmojiMatch { start, end, name: found.name })
    }
    fn next_token(&self, start: i32) -> Option<EmojiToken> {
        let shortcode = self.next_shortcode(start);
        // One without a name hides those behind it, as in the source.
        let surrogate = self.unicode.iter().find(|it| it.start >= start).filter(|it| !it.name.is_empty());
        match (shortcode, surrogate) {
            (Some(code), Some(emoji)) if code.start <= emoji.start => {
                Some(EmojiToken { found: code, surrogate: false })
            }
            (_, Some(emoji)) => Some(EmojiToken { found: emoji.clone(), surrogate: true }),
            (Some(code), None) => Some(EmojiToken { found: code, surrogate: false }),
            (None, None) => None,
        }
    }
}

struct EmojiTokenEdit {
    start: i32,
    end: i32,
    replacement: ComposerInsertPayload,
}

fn display_length(payload: &ComposerInsertPayload) -> i32 {
    match payload {
        ComposerInsertPayload::Text { text } => text.len(),
        ComposerInsertPayload::Mention { display, .. }
        | ComposerInsertPayload::CustomEmoji { display, .. }
        | ComposerInsertPayload::StandardEmoji { display, .. } => display.len(),
    }
}

/// `/^skin-tone-[1-5]$/`
fn is_skin_tone(name: &Wide) -> bool {
    let tone = name.starts_with("skin-tone-").then(|| name.tail(10));
    tone.is_some_and(|tone| matches!(tone.units(), [digit] if (b'1' as u16..=b'5' as u16).contains(digit)))
}

fn convert_emoji_shortcode(
    node: Key,
    resolve: &dyn Fn(&Wide) -> Option<ComposerInsertPayload>,
    parser_flags: u32,
) {
    if node.format() & format::CODE != 0 || is_reaction_shorthand_text(&ROOT.text_content()) {
        return;
    }
    if !node.parent().is_some_and(|it| it.kind() == "paragraph" || is_composer_blockquote_line_node(it)) {
        return;
    }
    let text = node.text_content();
    let has_colon = || text.units().contains(&(b':' as u16));
    let unicode = unicode_matches(&text);
    if unicode.is_empty() && !has_colon() {
        return;
    }
    let Some((source, offset)) = paragraph_source_position(node) else { return };
    let typed = read_typed_emoji_source(&source, parser_flags);
    let node_source = NodeEmojiSource { typed, offset, length: text.len(), unicode };
    let mut edits: Vec<EmojiTokenEdit> = Vec::new();
    let mut search_from = 0;
    while let Some(EmojiToken { found, surrogate }) = node_source.next_token(search_from) {
        let TypedEmojiMatch { start, end, name } = found;
        search_from = end;
        if is_inside_markdown_code(&source, offset + start, offset + end, parser_flags) {
            continue;
        }
        if node_source.typed.escapes.contains(&(offset + start - 1)) {
            if surrogate {
                let text = Wide::from(":").concat(&name).concat(&":".into());
                edits.push(EmojiTokenEdit { start, end, replacement: ComposerInsertPayload::Text { text } });
            }
            continue;
        }
        if start == 0 && is_skin_tone(&name) && tint_previous(node, start, end, &name, resolve) {
            return;
        }
        if let Some(replacement) = resolve(&name) {
            edits.push(EmojiTokenEdit { start, end, replacement });
        } else if !surrogate {
            search_from = end - 1;
        }
    }
    if !edits.is_empty() {
        apply_edits(node, edits);
    }
}

/// A skin tone right behind an emoji colours that one.
fn tint_previous(
    node: Key,
    start: i32,
    end: i32,
    tone: &Wide,
    resolve: &dyn Fn(&Wide) -> Option<ComposerInsertPayload>,
) -> bool {
    let Some(previous) = node.prev() else { return false };
    let Some(name) = previous.with(|emoji: &ComposerStandardEmojiNode| emoji.name.clone()) else { return false };
    let base = name.split("::").next().unwrap_or("");
    let combined = resolve(&Wide::from(base).concat(&"::".into()).concat(tone));
    let Some(combined @ ComposerInsertPayload::StandardEmoji { .. }) = combined else { return false };
    let selection = capture_selection_offsets();
    let previous_start = get_composer_node_display_start(previous);
    let previous_length = previous.text_size();
    let Some(target) = node.split_text(&[start, end]).first().copied() else { return true };
    let replacement = create_composer_insert_node(&combined, false);
    previous.replace(replacement, false);
    target.remove(false);
    match selection.zip(previous_start) {
        Some((selection, previous_start)) => {
            let covered = previous_length + end - start;
            select(adjust_embed_caret(selection, Some(previous_start), 0, covered, display_length(&combined)));
        }
        None => super::composer_offsets::select_composer_node_boundary(replacement, true),
    }
    true
}

fn apply_edits(node: Key, edits: Vec<EmojiTokenEdit>) {
    let mut selection = capture_selection_offsets();
    let node_start = get_composer_node_display_start(node);
    for EmojiTokenEdit { start, end, replacement } in edits.into_iter().rev() {
        if let ComposerInsertPayload::Text { text } = &replacement {
            node.splice_text(start, end - start, text, false);
        } else {
            let parts = node.split_text(&[start, end]);
            let Some(target) = parts.get((start > 0) as usize) else { break };
            target.replace(create_composer_insert_node(&replacement, false), false);
        }
        let length = display_length(&replacement);
        selection = selection.map(|selection| adjust_embed_caret(selection, node_start, start, end, length));
    }
    if let Some(selection) = selection {
        select(selection);
    }
}

fn select(selection: ComposerSelectionOffsets) {
    select_composer_range(selection.anchor, selection.focus);
}

fn adjust_embed_caret(
    selection: ComposerSelectionOffsets,
    node_start: Option<i32>,
    token_start: i32,
    token_end: i32,
    new_length: i32,
) -> ComposerSelectionOffsets {
    let Some(node_start) = node_start else { return selection };
    let (start, end) = (node_start + token_start, node_start + token_end);
    let adjust = |offset: i32| {
        if offset <= start {
            offset
        } else if offset >= end {
            offset + new_length - (token_end - token_start)
        } else {
            start + new_length
        }
    };
    ComposerSelectionOffsets { anchor: adjust(selection.anchor), focus: adjust(selection.focus) }
}
