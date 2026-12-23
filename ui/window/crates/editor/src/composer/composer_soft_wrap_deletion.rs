// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerSoftWrapDeletion.ts

//! Backspace at the beginning of a line that was wrapped takes the character before it.

use crate::core::commands::*;
use crate::core::dom;
use crate::core::editor::Editor;
use crate::core::node::Key;
use crate::core::selection::PointKind;
use crate::core::update;
use web_sys::{Node, Selection};

type DomCaret = (Node, u32);

fn read_dom_caret(selection: &Selection) -> Option<DomCaret> {
    Some((selection.anchor_node()?, selection.anchor_offset()))
}

fn is_same_dom_caret(left: &DomCaret, right: &DomCaret) -> bool {
    left.1 == right.1 && left.0.is_same_node(Some(&right.0))
}

fn is_plain_text_node(node: Key) -> bool {
    node.is_text() && !node.is_segmented() && !node.is_token()
}

fn delete_character_across_soft_wrap(editor: &Editor) -> Option<()> {
    let selection = update::selection().filter(|selection| selection.is_collapsed())?;
    let (anchor, offset) = (selection.anchor.key(), selection.anchor.offset());
    if !selection.anchor.is_text() || !is_plain_text_node(anchor) {
        return None;
    }
    let page = dom::selection()?;
    let origin: DomCaret = (dom::first_text(editor.element_of(anchor)?.as_ref())?.into(), offset as u32);
    let back = || dom::base_and_extent(&page, &origin.0, offset, &origin.0, offset);
    let step = || {
        dom::modify(&page, "move", "backward", "character");
        read_dom_caret(&page)
    };
    back();
    // Only at a wrap does the caret first go to the same place at the end of the line above.
    let landed = step().filter(|first| is_same_dom_caret(first, &origin)).and_then(|_| step());
    back();
    let landed = landed.filter(|landed| !is_same_dom_caret(landed, &origin))?;
    let node = dom::as_text(&landed.0).and_then(|text| dom::key_near(text, editor.id()));
    let node = node.filter(|node| node.exists() && is_plain_text_node(*node))?;
    let landed = landed.1 as i32;
    let fits = landed <= node.text_size() && node.parent() == anchor.parent() && node.parent().is_some();
    if !fits || (node == anchor && landed >= offset) {
        return None;
    }
    selection.focus.set(node, landed, PointKind::Text);
    if selection.is_collapsed() {
        return None;
    }
    selection.remove_text();
    Some(())
}

pub fn register_composer_soft_wrap_deletion(editor: &Editor) -> Off {
    let weak = editor.downgrade();
    editor.on_command(DELETE_CHARACTER, Priority::High, move |backward| {
        let editor = weak.upgrade().filter(|editor| *backward && !editor.is_composing());
        editor.is_some_and(|editor| delete_character_across_soft_wrap(&editor).is_some())
    })
}
