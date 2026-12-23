// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerLineBoundary.ts

//! Home and End beside mentions and emoji, and typing where a line begins or ends with one.

use super::composer_offsets::{capture_selection_offsets, select_composer_node_boundary, select_composer_range};
use crate::core::commands::Off;
use crate::core::dom;
use crate::core::editor::Editor;
use crate::core::update::{self, UpdateOptions};
use crate::core::wide::Wide;
use std::cell::Cell;
use std::rc::Rc;
use view::{Listen, Listener};
use wasm_bindgen::JsCast;
use web_sys::{DomRect, Element, HtmlElement, InputEvent, KeyboardEvent, Node};

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Start,
    End,
}

pub fn move_selection_to_line_boundary(event: &KeyboardEvent, root: &HtmlElement, editor: &Editor) -> bool {
    let edge = match event.key().as_str() {
        "Home" => Edge::Start,
        "End" => Edge::End,
        _ => return false,
    };
    if event.ctrl_key() || event.meta_key() || event.alt_key() {
        return false;
    }
    let Some(selection) = dom::selection().filter(|selection| selection.range_count() > 0) else { return false };
    let Some(focus) = selection.focus_node() else { return false };
    event.prevent_default();
    let extend = event.shift_key();
    let caret = caret_rect_at(&focus, selection.focus_offset());
    let target = caret.and_then(|caret| line_boundary_point(root, caret.top() + caret.height() / 2.0, edge));
    let Some((node, offset)) = target else {
        let direction = if edge == Edge::Start { "backward" } else { "forward" };
        dom::modify(&selection, if extend { "extend" } else { "move" }, direction, "lineboundary");
        return true;
    };
    let Some(island) = island_at_boundary(root, &node, offset, edge) else {
        let _ = match extend {
            true => selection.extend_with_offset(&node, offset),
            false => selection.collapse_with_offset(Some(&node), offset),
        };
        return true;
    };
    let id = editor.id();
    editor.update(move || {
        let Some(node) = dom::key_near(&island, id).filter(|node| node.exists()) else { return };
        let anchor = if extend { capture_selection_offsets() } else { None };
        select_composer_node_boundary(node, edge == Edge::End);
        if let Some((anchor, focus)) = anchor.zip(capture_selection_offsets()) {
            select_composer_range(anchor.anchor, focus.focus);
        }
    });
    true
}

fn last_rect(range: &web_sys::Range) -> Option<DomRect> {
    let rects = range.get_client_rects()?;
    rects.item(rects.length().checked_sub(1)?)
}

fn caret_rect_at(node: &Node, offset: u32) -> Option<DomRect> {
    let range = view::dom::document().create_range().ok()?;
    range.set_start(node, offset).ok()?;
    range.collapse_with_to_start(true);
    if let Some(rect) = last_rect(&range) {
        return Some(rect);
    }
    let children = node.child_nodes();
    let neighbour = children.item(offset).or_else(|| children.item(offset.checked_sub(1)?));
    let neighbour = neighbour.unwrap_or_else(|| node.clone());
    if let Some(element) = neighbour.dyn_ref::<Element>() {
        return Some(element.get_bounding_client_rect());
    }
    range.select_node_contents(&neighbour).ok()?;
    range.get_client_rects()?.item(0)
}

fn line_boundary_point(root: &HtmlElement, y: f64, edge: Edge) -> Option<(Node, u32)> {
    let bounds = root.get_bounding_client_rect();
    let x = if (edge == Edge::Start) != dom::is_rtl(root) { bounds.left() + 1.0 } else { bounds.right() - 1.0 };
    dom::position_from_point(x, y).filter(|(node, _)| root.contains(Some(node)))
}

/// A mention or an emoji at that place, which the caret cannot stand in.
fn island_at_boundary(root: &HtmlElement, node: &Node, offset: u32, edge: Edge) -> Option<HtmlElement> {
    let element = node.dyn_ref::<Element>().cloned().or_else(|| node.parent_element());
    let enclosing = element.and_then(|it| it.closest("[contenteditable=\"false\"]").ok().flatten());
    if let Some(enclosing) = enclosing.filter(|enclosing| root.contains(Some(enclosing))) {
        return enclosing.dyn_into().ok();
    }
    let at = if edge == Edge::Start { Some(offset) } else { offset.checked_sub(1) };
    let neighbour = node.child_nodes().item(at?)?.dyn_into::<HtmlElement>().ok()?;
    (neighbour.content_editable() == "false").then_some(neighbour)
}

/// Between a line break and a decorator the browser would type in the wrong place.
fn insert_at_line_edge(text: Wide) -> bool {
    let selection = update::selection().filter(|it| it.is_collapsed() && !it.anchor.is_text());
    let Some(selection) = selection else { return false };
    let (parent, offset) = (selection.anchor.key(), selection.anchor.offset());
    let Some((previous, next)) = parent.child_at(offset - 1).zip(parent.child_at(offset)) else { return false };
    let is_edge = (previous.is_line_break() && next.is_decorator()) || (previous.is_decorator() && next.is_line_break());
    if is_edge {
        selection.insert_text(text);
    }
    is_edge
}

pub fn register_composer_line_start_insertion(editor: &Editor) -> Off {
    let weak = editor.downgrade();
    editor.on_root(move |root, _| {
        let weak = weak.clone();
        let before_input = move |event: InputEvent| {
            let Some(editor) = weak.upgrade().filter(|editor| !editor.is_composing()) else { return };
            let Some(text) = dom::event_data(&event).filter(|_| event.input_type() == "insertText") else { return };
            let handled = Rc::new(Cell::new(false));
            let (text, told) = (Wide::from_js(&text), handled.clone());
            editor.update_with(UpdateOptions::discrete(), move || told.set(insert_at_line_edge(text)));
            if handled.get() {
                event.prevent_default();
                event.stop_immediate_propagation();
            }
        };
        let capture = Listen { capture: true, ..Listen::default() };
        let listener = Listener::with(root?, "beforeinput", capture, before_input);
        Some(Box::new(move || drop(listener)))
    })
}
