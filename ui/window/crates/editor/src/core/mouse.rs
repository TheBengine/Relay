// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalEvents.ts ($adjustMouseDrag)

//! Selecting with the mouse next to chips, where the browser alone would stop inside or beside the wrong one.

use super::caret::Caret;
use super::dom;
use super::dom_selection::resolve_point;
use super::editor::Editor;
use super::node::Key;
use super::selection::{Point, RangeSel};
use super::tree::Dir;
use super::update;
use wasm_bindgen::JsCast;
use web_sys::{DomRect, Element, MouseEvent, Node};

pub(super) fn adjust(editor: &Editor, event: &MouseEvent, focus_dom: Option<&Node>) {
    let before = update::selection().map(|selection| selection.copy());
    move_focus(editor, event, focus_dom);
    let Some(after) = update::selection() else { return };
    if before.as_ref() != Some(&after) {
        if let Some(drag) = &*editor.0.input.drag.borrow() {
            drag.adjusted.set(true);
        }
    }
    if event.type_() == "mousedown" {
        after.refresh_format(before.map(|before| before.anchor.key()));
    }
}

fn leaf(node: Key, dir: Dir) -> Option<Key> {
    match dir {
        _ if !node.is_element() => Some(node),
        Dir::Next => node.last_descendant(),
        Dir::Previous => node.first_descendant(),
    }
}

/// `$getAdjacentNode`: what lies beside a point.
pub fn adjacent(point: &Point, backward: bool) -> Option<Key> {
    let node = point.key();
    let offset = point.offset();
    if !point.is_text() {
        return beside(node, backward, offset);
    }
    if offset != if backward { 0 } else { node.text_size() } {
        return None;
    }
    let sibling = if backward { node.prev() } else { node.next() };
    sibling.or_else(|| beside(node.parent()?, backward, node.index() + !backward as i32))
}
fn beside(element: Key, backward: bool, offset: i32) -> Option<Key> {
    let (mut block, mut offset) = (element, offset);
    if let Some(parent) = element.parent() {
        if offset == if backward { 0 } else { element.size() } {
            offset = element.index() + !backward as i32;
            block = parent;
        }
    }
    block.child_at(if backward { offset - 1 } else { offset })
}

fn css(element: &Element, name: &str) -> String {
    let style = view::dom::window().get_computed_style(element).ok().flatten();
    style.and_then(|style| style.get_property_value(name).ok()).unwrap_or_default()
}

fn move_focus(editor: &Editor, event: &MouseEvent, focus_dom: Option<&Node>) {
    let near = |dom: &Node| dom::key_near(dom, editor.id()).filter(|key| key.exists());
    let previous = update::previous_selection();
    let is_press = event.type_() == "mousedown";
    let is_caret = is_press && !event.shift_key();
    let chip = focus_dom.and_then(near).filter(|node| node.is_decorator());
    if let Some(chip) = chip {
        if !is_press {
            if let Some(previous) = &previous {
                update::set_selection(Some(previous.copy()));
            }
        } else if is_caret && chip.is_inline() {
            chip.select_previous(None, None);
        }
    }
    let current = update::selection();
    let selection = match &current {
        Some(current) => Some(current.clone()),
        None if is_caret => Some(RangeSel::at_root()),
        None => previous.as_ref().map(|previous| previous.copy()),
    };
    let Some(selection) = selection.filter(|selection| !is_caret || selection.is_collapsed()) else { return };
    let (anchor, focus) = (&selection.anchor, &selection.focus);
    if let Some(previous) = previous.filter(|_| !is_press) {
        anchor.take_place_of(previous.anchor.place());
    }
    let (x, y) = (event.client_x() as f64, event.client_y() as f64);
    let document = view::dom::document();
    let hit = document.element_from_point(x as f32, y as f32).and_then(|dom| near(&dom));
    let block = hit.filter(|hit| hit.is_element() && !hit.is_inline()).and_then(|hit| {
        if hit.is_root() {
            focus.key().nearest(|key| key.is_element() && !key.is_inline())
        } else {
            Some(hit)
        }
    });
    let sides = block.map(Key::children).unwrap_or_default().into_iter();
    let sides = sides.flat_map(|child| [Dir::Previous, Dir::Next].map(|dir| Some(Caret::sibling(child, dir))));
    let Ok(range) = document.create_range() else { return };
    let mut off_line = None;
    for caret in std::iter::once(None).chain(sides) {
        let node = match caret {
            Some(caret) => leaf(caret.origin, caret.dir),
            None => hit,
        };
        let node = node.filter(|node| node.is_decorator() && node.is_inline() && Some(*node) != off_line);
        let Some((node, dom)) = node.and_then(|node| Some((node, editor.element_of(node)?))) else { continue };
        let _ = range.select_node_contents(&dom);
        let (contents, own) = (range.get_bounding_client_rect(), dom.get_bounding_client_rect());
        let rect = if contents.height() > own.height() { contents } else { own };
        if caret.is_some() && (y < rect.top() || y > rect.bottom()) {
            off_line = Some(node);
            continue;
        }
        let is_rtl = css(&dom.parent_element().unwrap_or_else(|| dom.clone().into()), "direction") == "rtl";
        let middle = rect.left() + rect.right();
        let is_after = (x * 2.0 > middle) != is_rtl;
        let dir = if is_after { Dir::Next } else { Dir::Previous };
        let is_at_edge = |caret: Caret| {
            let Some(sibling) = caret.node().filter(|sibling| !sibling.is_line_break()) else { return true };
            let rects = editor.element_of(sibling).map(|dom| dom.get_client_rects());
            let rect: Option<DomRect> = rects.and_then(|rects| {
                rects.item(if is_after { 0 } else { rects.length().checked_sub(1)? })
            });
            rect.is_some_and(|rect| {
                if is_after == is_rtl {
                    rect.right() * 2.0 > middle
                } else {
                    rect.left() * 2.0 < middle
                }
            })
        };
        if caret.is_none_or(|caret| caret.dir == dir && css(&dom, "float") == "none" && is_at_edge(caret)) {
            if adjacent(focus, is_after).and_then(|node| leaf(node, dir)) != Some(node) {
                let beside = Caret::sibling(node, dir);
                focus.set_caret(beside);
                if is_caret {
                    anchor.set_caret(beside);
                }
            }
            if current.is_none() {
                update::set_selection(Some(selection));
            }
            return;
        }
    }
    if chip.is_some() && !is_press {
        let caret = dom::caret_from_point(x, y);
        let node = caret.get(0).dyn_into::<Node>().ok();
        let offset = caret.get(1).as_f64().unwrap_or(0.0) as i32;
        if let Some((place, _)) = node.and_then(|node| resolve_point(&node, offset, None, editor)) {
            focus.set_place(place);
        }
    }
}
