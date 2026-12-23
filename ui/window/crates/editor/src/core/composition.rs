// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalEvents.ts

//! Writing with an input method: from the first sign to the last.

use super::commands::*;
use super::dom::{self, Points};
use super::editor::Editor;
use super::input::{data_of, read_written, update_text};
use super::node::Key;
use super::text_dom::COMPOSITION_SUFFIX;
use super::update::{self, tag, Active};
use super::wide::Wide;
use web_sys::CompositionEvent;

const KEY_TO_COMPOSITION_MS: f64 = 30.0;

pub(super) fn composition_start(event: &CompositionEvent) -> bool {
    let Some((editor, selection)) = Active::editor().zip(update::selection()) else { return true };
    if editor.is_composing() {
        return true;
    }
    let anchor = &selection.anchor;
    let node = anchor.key();
    update::set_composition_key(Some(node));
    update::add_tag(tag::COMPOSITION_START);
    let is_text = anchor.is_text();
    let offset = anchor.offset();
    let other_look = is_text && (node.format() != selection.format() || node.style() != selection.style());
    let takes_none = is_text
        && (node.is_token_or_segmented()
            || (offset == 0 && !node.can_insert_text_before())
            || (offset == node.text_size() && !node.can_insert_text_after()));
    // An input method that begins with a key writes into a text of its own.
    let by_key = event.time_stamp() < editor.0.input.last_key_down.get() + KEY_TO_COMPOSITION_MS;
    if by_key || !is_text || !selection.is_collapsed() || other_look || takes_none {
        editor.dispatch(CONTROLLED_TEXT_INSERTION, Insertion::Text(COMPOSITION_SUFFIX.into()));
        if let Some(selection) = update::selection() {
            update::set_composition_key(Some(selection.anchor.key()));
        }
    }
    true
}

pub(super) fn composition_end(event: &CompositionEvent) -> bool {
    if let Some(editor) = Active::editor() {
        finish_composition(&editor, data_of(event).as_ref());
        update::add_tag(tag::COMPOSITION_END);
    }
    true
}

fn finish_composition(editor: &Editor, data: Option<&Wide>) {
    let composed = editor.0.composition_key.get();
    update::set_composition_key(None);
    if let Some((key, data)) = composed.zip(data) {
        if data.is_empty() {
            let dom = editor.element_of(key).filter(|_| key.is_text()).and_then(|dom| dom::first_text(&dom));
            if let Some(text) = dom {
                let points = dom::selection().map(|selection| Points::of(&selection));
                let points = points.filter(|points| points.anchor.as_ref() == Some(text.as_ref()));
                let offsets = points.map(|points| (points.anchor_offset, points.focus_offset));
                update_text(key, Wide::from_js(&dom::text_data(&text)), offsets, true);
            }
            return unsegment(editor, composed);
        }
        if data.ends_with("\n") {
            if let Some(selection) = update::selection() {
                selection.anchor.set_place(selection.focus.place());
                editor.dispatch(KEY_ENTER, None);
                return unsegment(editor, composed);
            }
        }
        if key.is_text() && key.is_token_or_segmented() {
            key.mark_dirty();
            let selection = update::selection().filter(|selection| selection.anchor.key() == key);
            let offset = Some(selection.map_or(key.text_size(), |selection| selection.anchor.offset()));
            return key.select(offset, offset).insert_text(data.clone());
        }
    }
    read_written(true, data);
    unsegment(editor, composed);
}

/// `$cleanupComposedSubclass`: a word that was written into is an ordinary text from then on.
fn unsegment(editor: &Editor, composed: Option<Key>) {
    let segmented = editor.0.input.composed_segmented.take();
    let Some(node) = composed.filter(|key| segmented == Some(*key) && key.is_text()) else { return };
    if node.is::<super::node::Text>() || node.is_token_or_segmented() || !node.is_attached() {
        return;
    }
    let selection = update::selection().filter(|selection| selection.anchor.key() == node);
    let plain = Key::text(node.text_content()).set_format(node.format()).set_style(node.style());
    node.replace(plain, false);
    if let Some(selection) = selection {
        let offset = Some(selection.anchor.offset().min(plain.text_size()));
        plain.select(offset, offset);
    }
}
