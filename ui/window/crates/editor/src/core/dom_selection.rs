// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalSelection.ts

//! From the browser's selection to the field's, and back.

use ui_base::accessibility::focus_without_scrolling;
use super::dom::{self, Points};
use super::editor::{Editor, Tags};
use super::node::{Key, ROOT};
use super::selection::{Point, PointKind, RangeSel};
use super::update::tag;
use super::{caret, mutations, scroll};
use std::cell::Cell;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, Node, Selection, UiEvent};

const SELECTION_KEYS: [&str; 11] = [
    " ", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowUp", "Backspace", "Delete", "End", "Enter", "Home", "Tab",
];

type Place = (Key, i32, PointKind);

fn node_near(dom: &Node, editor: &Editor) -> Option<Key> {
    dom::key_near(dom, editor.id()).filter(|key| key.exists())
}

/// A field inside a chip has the caret.
pub(super) fn is_captured(active: Option<&Element>, editor: &Editor) -> bool {
    let Some(active) = active else { return false };
    let is_input = matches!(active.node_name().as_str(), "INPUT" | "TEXTAREA");
    let is_editable = active.dyn_ref::<HtmlElement>().is_some_and(|dom| dom.content_editable() == "true");
    (is_input || (is_editable && dom::editor_on(active) == 0)) && node_near(active, editor).is_some()
}

pub(super) fn is_within(editor: &Editor, anchor: Option<&Node>, focus: Option<&Node>) -> bool {
    let Some((root, anchor)) = editor.root_element().zip(anchor) else { return false };
    root.contains(Some(anchor))
        && root.contains(focus)
        && dom::editor_near(anchor) == editor.id()
        && editor.read_latest(|| !is_captured(dom::active_element().as_ref(), editor))
}

/// `$internalResolveSelectionPoint`; true when the browser's point lies where the field would not put it.
pub(super) fn resolve_point(dom: &Node, offset: i32, last: Option<Key>, editor: &Editor) -> Option<(Place, bool)> {
    if dom::as_html(dom).is_none() {
        let text = node_near(dom, editor).filter(|node| node.is_text())?;
        return Some(((text, caret::clamp_offset(text, offset), PointKind::Text), false));
    }
    let nodes = dom.child_nodes();
    let count = nodes.length() as i32;
    let to_end = offset == count && count > 0;
    let dirty = dom::key_on(dom, editor.id()).is_none() && !dom::captures_selection(dom, editor.id());
    let edge = |text: Key| Some(((text, if to_end { text.text_size() } else { 0 }, PointKind::Text), dirty));
    let child = nodes.item(if to_end { count - 1 } else { offset } as u32);
    if let Some(text) = child.and_then(|child| node_near(&child, editor)).filter(|node| node.is_text()) {
        return edge(text);
    }
    let mut element = node_near(dom, editor)?;
    if !element.is_element() {
        let before = offset == 0 && element.is_decorator();
        return Some(((element.parent()?, element.index() + !before as i32, PointKind::Element), dirty));
    }
    let mut index = if editor.element_of(element).is_some_and(|own| own.is_same_node(Some(dom))) || element == ROOT {
        offset.min(element.size())
    } else {
        let index = element.index();
        element = element.parent()?;
        index
    };
    if to_end && index >= element.size() {
        index = (element.size() - 1).max(0);
    }
    let mut child = element.child_at(index);
    let enters = |inner: &Key| {
        let parent = inner.parent();
        inner.is_element() && (last.is_none() || parent.is_none_or(|parent| !parent.can_be_empty()) || parent != last)
    };
    if let Some(inner) = child.filter(enters) {
        match if to_end { inner.last_descendant() } else { inner.first_descendant() } {
            None => element = inner,
            Some(descendant) => {
                child = Some(descendant);
                element = if descendant.is_element() { descendant } else { descendant.parent()? };
            }
        }
        index = 0;
    }
    if let Some(text) = child.filter(|child| child.is_text()) {
        return edge(text);
    }
    if child != Some(element) && to_end {
        index = element.size().min(index + 1);
    }
    Some(((element, index, PointKind::Element), dirty))
}

/// `$resolveSelectionPointOnBoundary`: of two places that look the same, the one to write in.
fn prefer_side(point: &Point, backward: bool, collapsed: bool) {
    let node = point.key();
    let before = point.offset() == 0;
    if !before && point.offset() != node.text_size() {
        return;
    }
    let beside = |node: Key| if before { node.prev() } else { node.next() };
    let sibling = beside(node);
    let is_inline_element = sibling.is_some_and(|sibling| sibling.is_element() && sibling.is_inline());
    if before != backward && is_inline_element && (!before || !collapsed) {
        let Some(sibling) = sibling else { return };
        point.set(sibling, if before { sibling.size() } else { 0 }, PointKind::Element);
    } else if before && !backward {
        if let Some(sibling) = sibling.filter(|sibling| sibling.is_text() && !node.is_unmergeable()) {
            point.set(sibling, sibling.text_size(), PointKind::Text);
        }
    } else if sibling.is_none() && (collapsed || (!before && backward)) {
        let Some(parent) = node.parent().filter(|parent| parent.is_inline()) else { return };
        if before || (!parent.can_insert_text_after() && parent.text_size() > 1) {
            if let Some(sibling) = beside(parent).filter(|sibling| sibling.is_text()) {
                point.set(sibling, if before { sibling.text_size() } else { 0 }, PointKind::Text);
            }
        }
    }
}

/// `$internalResolveSelectionPoints`; it is dirty when the browser's selection has to be put right.
pub(super) fn resolve(points: &Points, editor: &Editor, last: Option<&RangeSel>) -> Option<RangeSel> {
    if !is_within(editor, points.anchor.as_ref(), points.focus.as_ref()) {
        return None;
    }
    let (anchor_dom, focus_dom) = points.anchor.as_ref().zip(points.focus.as_ref())?;
    let (last_anchor, last_focus) = (last.map(|last| last.anchor.key()), last.map(|last| last.focus.key()));
    let (anchor, anchor_dirty) = resolve_point(anchor_dom, points.anchor_offset, last_anchor, editor)?;
    let (focus, focus_dirty) = resolve_point(focus_dom, points.focus_offset, last_focus, editor)?;
    if anchor.2 == PointKind::Element && focus.2 == PointKind::Element {
        let in_chip = |dom| node_near(dom, editor).is_some_and(|node| node.is_decorator());
        if in_chip(anchor_dom) && in_chip(focus_dom) {
            return None;
        }
    }
    let (format, style) = last.map_or((0, "".into()), |last| (last.format(), last.style()));
    let selection = RangeSel::new(anchor, focus, format, style);
    let (anchor, focus) = (&selection.anchor, &selection.focus);
    if anchor.is_text() && focus.is_text() {
        let (backward, collapsed) = (anchor.is_before(focus), anchor == focus);
        prefer_side(anchor, backward, collapsed);
        prefer_side(focus, !backward, collapsed);
        if collapsed {
            focus.set_place(anchor.place());
        }
    }
    selection.set_dirty(anchor_dirty || focus_dirty);
    Some(selection)
}

thread_local!(static DRAWN: Cell<bool> = const { Cell::new(false) });

/// For a change that comes from drawing a component. React draws in a `message` event of its own unless
/// another event asked for it, and then the field keeps its selection. Ours draws without one.
pub fn while_drawn<R>(f: impl FnOnce() -> R) -> R {
    let before = DRAWN.replace(true);
    let result = f();
    DRAWN.set(before);
    result
}

/// `$internalCreateRangeSelection`: read from the page when the present event may have moved it.
pub fn from_page(editor: &Editor, event: Option<&Event>) -> Option<RangeSel> {
    from_page_after(editor.state().selection(), editor, event)
}
pub(super) fn from_page_after(last: Option<RangeSel>, editor: &Editor, event: Option<&Event>) -> Option<RangeSel> {
    editor.root_element()?;
    let event = event.cloned().or_else(dom::current_event);
    let kind = event.as_ref().map(|event| event.type_());
    let is_change = kind.as_deref() == Some("selectionchange");
    let is_selection_key = kind.as_deref() == Some("keydown")
        && event.as_ref().and_then(|event| event.dyn_ref::<KeyboardEvent>()).is_some_and(|event| {
            (event.ctrl_key() || event.meta_key() || SELECTION_KEYS.contains(&event.key().as_str()))
                && dom::target_node(event.target()).is_some_and(|target| dom::editor_near(&target) == editor.id())
        });
    let from_dom = !mutations::is_processing()
        && !(kind.is_none() && DRAWN.get())
        && match kind.as_deref() {
            None | Some("selectionchange" | "beforeinput" | "compositionstart" | "compositionend" | "drop") => true,
            Some("keydown") => is_selection_key,
            Some("click") => event
                .as_ref()
                .and_then(|event| event.dyn_ref::<UiEvent>())
                .is_some_and(|event| event.detail() == 3),
            _ => false,
        };
    if let Some(last) = last.as_ref().filter(|_| !from_dom) {
        return Some(last.copy());
    }
    let points = Points::of(&dom::selection()?);
    if let Some(last) = last.as_ref().filter(|_| is_change || is_selection_key || kind.is_none()) {
        if !is_within(editor, points.anchor.as_ref(), points.focus.as_ref()) {
            return Some(last.copy());
        }
    }
    let selection = resolve(&points, editor, last.as_ref())?;
    let dirty = selection.is_dirty();
    if let Some(last) = &last {
        selection.refresh_format(Some(last.anchor.key()));
    }
    selection.set_dirty(dirty);
    Some(selection)
}

/// Where a point goes on the page.
fn dom_place(point: &Point, editor: &Editor) -> Option<Node> {
    let dom = if point.key() == ROOT { editor.root_element()? } else { editor.element_of(point.key())? };
    if point.is_text() {
        return dom::first_text(&dom).map(Into::into);
    }
    Some(dom.into())
}

/// `$updateDOMSelection`.
pub(super) fn show(
    prev: Option<&RangeSel>,
    next: Option<&RangeSel>,
    editor: &Editor,
    native: &Selection,
    tags: &Tags,
    root: &HtmlElement,
) {
    let active = dom::active_element();
    if is_captured(active.as_ref(), editor) {
        return;
    }
    let now = Points::of(native);
    let Some(next) = next else {
        if prev.is_some() && is_within(editor, now.anchor.as_ref(), now.focus.as_ref()) {
            let _ = native.remove_all_ranges();
        }
        return;
    };
    let Some((anchor, focus)) = dom_place(&next.anchor, editor).zip(dom_place(&next.focus, editor)) else { return };
    let (anchor_offset, focus_offset) = (next.anchor.offset(), next.focus.offset());
    let collapsed = next.is_collapsed();
    let anchor_key = next.anchor.key();
    let other_look = if next.anchor.is_text() {
        anchor_key.format() != next.format() || anchor_key.style() != next.style()
    } else {
        prev.is_some_and(|prev| prev.anchor.is_text())
    };
    let changed = prev.is_none_or(|prev| prev.format() != next.format() || prev.style() != next.style());
    if collapsed && (other_look || changed) {
        editor.0.input.note_format(next);
    }
    let is_there = now.anchor_offset == anchor_offset
        && now.focus_offset == focus_offset
        && now.anchor.as_ref() == Some(&anchor)
        && now.focus.as_ref() == Some(&focus);
    if is_there && !(collapsed && dom::selection_kind(native) == "Range") {
        if !root.contains(active.as_deref()) {
            let other = active.as_ref().map_or(0, |active| dom::editor_near(active));
            if (other == 0 || other == editor.id()) && !tags.contains(tag::SKIP_SELECTION_FOCUS) {
                focus_without_scrolling(root);
            }
        }
        if next.anchor.is_text() {
            return;
        }
    }
    dom::base_and_extent(native, &anchor, anchor_offset, &focus, focus_offset);
    if collapsed && !tags.contains(tag::SKIP_SCROLL_INTO_VIEW) && has_focus(editor, root) {
        let child = anchor.child_nodes().item(anchor_offset as u32);
        let rect = match next.anchor.is_text() {
            true => native.get_range_at(0).ok().map(|range| scroll::caret_rect(&range)),
            false => child.and_then(|child| scroll::rect_of(&child)),
        };
        if let Some(rect) = rect {
            scroll::into_view(&rect, root, &anchor);
        }
    }
    editor.0.input.note_shown(Points { anchor: Some(anchor), anchor_offset, focus: Some(focus), focus_offset });
}

/// The root has the focus, or something in it that is not a field of its own.
fn has_focus(editor: &Editor, root: &HtmlElement) -> bool {
    dom::active_element().is_some_and(|active| {
        active == **root || (root.contains(Some(&active)) && dom::editor_on(&active) == editor.id())
    })
}
