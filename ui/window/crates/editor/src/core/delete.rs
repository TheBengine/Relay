// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalSelection.ts and @lexical/selection 0.54.0 src/range-selection.ts

//! Moving the selection as the browser would, and deleting what lies next to it.

use super::caret::{At, Caret, CaretRange};
use super::dom::{self, Points};
use super::node::{Key, Tab, ROOT};
use super::selection::{Point, PointKind, RangeSel};
use super::tree::Dir;
use super::update::{self, Active};
use super::wide::Wide;
use super::{dom_selection, range};
use wasm_bindgen::JsCast;
use web_sys::{Node, Selection};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Character,
    Word,
    LineBoundary,
}
impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Character => "character",
            Step::Word => "word",
            Step::LineBoundary => "lineboundary",
        }
    }
}

fn towards(backward: bool) -> Dir {
    if backward {
        Dir::Previous
    } else {
        Dir::Next
    }
}

/// `moveNativeSelection`: once more when the browser stood still inside a text.
fn move_native(selection: &Selection, alter: &str, backward: bool, step: Step) {
    let before = Points::of(selection);
    let direction = if backward { "backward" } else { "forward" };
    dom::modify(selection, alter, direction, step.name());
    let Some(node) = before.focus.as_ref().filter(|_| step == Step::Character) else { return };
    let Some(text) = dom::as_text(node) else { return };
    let offset = before.focus_offset;
    if if backward { offset > 0 } else { offset < text.length() as i32 } {
        let after = Points::of(selection);
        if after.focus.as_ref() == Some(node) && after.focus_offset == offset {
            dom::modify(selection, alter, direction, step.name());
        }
    }
}

/// Where a point is on the page.
fn dom_of(point: &Point) -> Option<Node> {
    let dom = Active::editor()?.element_of(point.key())?;
    if point.is_text() {
        return dom::first_text(&dom).map(Into::into);
    }
    Some(dom.into())
}

fn ensure_paragraph() {
    if let Some(paragraph) = range::refill(ROOT) {
        paragraph.select(None, None);
    }
}

impl RangeSel {
    pub fn modify(&self, extend: bool, backward: bool, step: Step) {
        if self.pass_decorators(extend, backward, step, true) {
            return;
        }
        let Some((editor, native)) = Active::editor().zip(dom::selection()) else { return };
        let focus_node = self.focus.key();
        if self.is_dirty() {
            if let Some((anchor, focus)) = dom_of(&self.anchor).zip(dom_of(&self.focus)) {
                dom::base_and_extent(&native, &anchor, self.anchor.offset(), &focus, self.focus.offset());
            }
        }
        if step == Step::Character && focus_node.is_text() && focus_node.is_unmergeable() {
            let edge = if backward { 0 } else { focus_node.text_size() };
            let sibling = focus_node.sibling(towards(backward)).filter(|sibling| sibling.is_text());
            if let Some(sibling) = sibling.filter(|_| self.focus.offset() == edge) {
                if extend {
                    let offset = if backward { sibling.text_size() - 1 } else { 1 };
                    self.focus.set(sibling, offset, PointKind::Text);
                    return;
                }
                if let Some(text) = editor.element_of(sibling).and_then(|dom| dom::first_text(&dom)) {
                    let offset = if backward { text.length() as i32 } else { 0 };
                    dom::base_and_extent(&native, &text, offset, &text, offset);
                }
            }
        }
        move_native(&native, if extend { "extend" } else { "move" }, backward, step);
        if let Some(landed) = native.get_range_at(0).ok().filter(|_| native.range_count() > 0) {
            let landed = Points::of_range(&landed);
            self.apply_dom_range(&landed);
            self.set_dirty(true);
            if extend {
                self.shrink_to_root(backward);
                let now = Points::of(&native);
                if now.anchor != landed.anchor || now.anchor_offset != landed.anchor_offset {
                    self.swap_points();
                }
            }
        }
        if step == Step::LineBoundary {
            self.pass_decorators(extend, backward, step, false);
        }
    }

    pub fn apply_dom_range(&self, points: &Points) {
        let Some(editor) = Active::editor() else { return };
        if let Some(found) = dom_selection::resolve(points, &editor, editor.state().selection().as_ref()) {
            self.anchor.take_place_of(found.anchor.place());
            self.focus.take_place_of(found.focus.place());
            if found.is_dirty() {
                self.set_dirty(true);
            }
        }
    }
    fn swap_points(&self) {
        let (anchor, focus) = (self.anchor.place(), self.focus.place());
        self.anchor.take_place_of(focus);
        self.focus.take_place_of(anchor);
    }
    fn shrink_to_root(&self, backward: bool) -> bool {
        let nodes = self.nodes();
        let valid: Vec<Key> = nodes.iter().copied().filter(|node| node.is_in(ROOT)).collect();
        if valid.len() == nodes.len() {
            return false;
        }
        let Some(edge) = (if backward { valid.first() } else { valid.last() }) else { return false };
        let element = if edge.is_element() { *edge } else { edge.parent().unwrap_or(ROOT) };
        if backward {
            element.select_start();
        } else {
            element.select_end();
        }
        true
    }

    /// `$modifySelectionAroundDecoratorsAndBlocks`: true when the browser is not needed.
    fn pass_decorators(&self, extend: bool, backward: bool, step: Step, blocks_too: bool) -> bool {
        if !extend && step == Step::Character && !self.is_collapsed() {
            let to_anchor = backward != self.is_backward();
            let (from, to) = if to_anchor { (&self.anchor, &self.focus) } else { (&self.focus, &self.anchor) };
            to.set_place(from.place());
            return true;
        }
        let initial = self.focus.caret(towards(backward));
        let is_line = step == Step::LineBoundary;
        let (mut focus, mut check_block) = (None, blocks_too);
        if !initial.can_extend() {
            for sibling in std::iter::successors(initial.adjacent(), |caret| caret.adjacent()) {
                check_block = false;
                let origin = sibling.origin;
                if !origin.is_decorator() {
                    break;
                }
                if origin.class().is_some_and(|class| class.is_isolated()) {
                    return true;
                }
                focus = Some(sibling);
                if !(is_line && origin.is_inline()) {
                    break;
                }
            }
            if check_block {
                for next in CaretRange::to_end(initial).carets() {
                    let origin = next.origin;
                    if next.is_child() {
                        if !origin.is_inline() {
                            focus = Some(next);
                        }
                    } else if origin.is_element() {
                        continue;
                    } else if origin.is_decorator() && !origin.is_inline() {
                        focus = Some(next);
                    }
                    break;
                }
            }
        }
        let Some(focus) = focus.map(Caret::normalized) else { return false };
        if !extend {
            self.anchor.set_caret(focus);
        }
        self.focus.set_caret(focus);
        check_block || !is_line
    }

    pub fn delete_character(&self, backward: bool) {
        let was_collapsed = self.is_collapsed();
        if !was_collapsed {
            self.widen_to_all();
        } else if self.delete_beside(backward) {
            return;
        }
        self.remove_text();
        let at_start = !self.anchor.is_text() && self.anchor.offset() == 0;
        if backward && !was_collapsed && self.is_collapsed() && at_start {
            ensure_paragraph();
        }
    }
    pub fn delete_line(&self, backward: bool) {
        self.delete_by(backward, Step::LineBoundary);
    }
    pub fn delete_word(&self, backward: bool) {
        self.delete_by(backward, Step::Word);
    }
    fn delete_by(&self, backward: bool, step: Step) {
        let was_collapsed = self.is_collapsed();
        if was_collapsed {
            self.extend_for_deletion(backward, step);
            if step == Step::LineBoundary {
                let stop = self.carets().carets().find(|caret| caret.is_sibling() && caret.origin.is_line_break());
                if let Some(stop) = stop {
                    self.focus.set_caret(stop.rewound());
                }
            }
        }
        let block = |point: &Point| point.key().nearest(Key::is_block);
        if step == Step::LineBoundary && !self.is_collapsed() && block(&self.anchor) != block(&self.focus) {
            self.focus.set_place(self.anchor.place());
        }
        if self.is_collapsed() {
            return self.delete_character(backward);
        }
        if !was_collapsed {
            self.widen_to_all();
        }
        self.remove_text();
    }
    fn widen_to_all(&self) {
        if !ROOT.is_empty() && range::covers(self.carets(), ROOT) {
            self.anchor.set(ROOT, 0, PointKind::Element);
            self.focus.set(ROOT, ROOT.size(), PointKind::Element);
        }
    }

    /// Selects what goes; true when it is already gone.
    fn delete_beside(&self, backward: bool) -> bool {
        let initial = CaretRange::to_end(self.anchor.caret(towards(backward)));
        let at_edge = initial.text_slices().iter().flatten().all(|slice| slice.distance == 0);
        if at_edge && self.delete_neighbour(initial) {
            return true;
        }
        self.extend_for_deletion(backward, Step::Character);
        if self.is_collapsed() {
            return backward && self.anchor.offset() == 0 && self.collapse_at_start();
        }
        let text_of = |point: &Point| point.is_text().then(|| point.key());
        let (anchor, focus) = (text_of(&self.anchor), text_of(&self.focus));
        if let Some(node) = focus.filter(|node| node.is_segmented()) {
            let offset = self.focus.offset();
            if Some(node) == anchor || offset != if backward { node.text_size() } else { 0 } {
                remove_segment(node, backward, offset);
                return true;
            }
        } else if let Some(node) = anchor.filter(|node| node.is_segmented()) {
            let offset = self.anchor.offset();
            if Some(node) == focus || offset != if backward { 0 } else { node.text_size() } {
                remove_segment(node, backward, offset);
                return true;
            }
        }
        self.keep_to_one_unit(backward);
        false
    }

    /// At the edge of a text: a chip or line break goes, or two blocks become one.
    fn delete_neighbour(&self, initial: CaretRange) -> bool {
        let (mut block, mut into) = (None, None::<Caret>);
        for caret in initial.carets() {
            let origin = caret.origin;
            if caret.is_child() {
                if !origin.is_inline() && block.is_some() {
                    into = Some(caret);
                }
                continue;
            }
            if into.is_some() {
                break;
            }
            if origin.is_element() {
                if !origin.is_inline() {
                    block = Some(origin);
                } else if !initial.anchor.origin.is_in(origin) {
                    break;
                }
                continue;
            }
            if origin.is_decorator() {
                if !origin.class().is_some_and(|class| class.is_isolated()) {
                    let container = origin.parent();
                    origin.remove(false);
                    if let Some(paragraph) = container.and_then(range::refill) {
                        paragraph.select_start();
                    }
                }
                return true;
            }
            if origin.is_line_break() {
                origin.remove(false);
                return true;
            }
            break;
        }
        let Some((caret, block)) = into.zip(block) else { return false };
        let target = caret.origin;
        if target.is_empty() && !block.is_empty() && target.parent() == block.parent() {
            target.remove(true);
            return true;
        }
        let anchor = if !target.is_empty() && block.is_empty() {
            Caret::sibling(block, caret.dir).rewound()
        } else {
            initial.anchor
        };
        self.set_carets(CaretRange::new(anchor, caret));
        self.remove_text();
        true
    }

    fn collapse_at_start(&self) -> bool {
        let mut at = Some(self.anchor.key());
        while let Some(node) = at {
            if node.is_element() {
                if node.class().is_some_and(|class| class.collapse_at_start(node)) {
                    return true;
                }
                if node.is_root() {
                    break;
                }
            }
            if node.prev().is_some() {
                break;
            }
            at = node.parent();
        }
        false
    }

    /// The browser may take a letter with its accents; only the last sign goes, unless it is an emoji.
    fn keep_to_one_unit(&self, backward: bool) {
        let node = self.anchor.key();
        if node != self.focus.key() || !self.anchor.is_text() || !self.focus.is_text() {
            return;
        }
        let (anchor, focus) = (self.anchor.offset(), self.focus.offset());
        let (start, last) = (anchor.min(focus), anchor.max(focus) - 1);
        if start != last && !dom::has_pair_or_emoji(&node.text_content().slice(start, last + 1).js()) {
            if backward {
                self.focus.set(node, last, PointKind::Text);
            } else {
                self.anchor.set(node, last, PointKind::Text);
            }
        }
    }

    /// `$extendSelectionForDeletion`: asks the browser how far a word, letter or line goes.
    fn extend_for_deletion(&self, backward: bool, step: Step) {
        if self.pass_decorators(true, backward, step, true) {
            return;
        }
        let Some((editor, native)) = Active::editor().zip(dom::selection()) else { return };
        let Some((anchor_dom, focus_dom)) = dom_of(&self.anchor).zip(dom_of(&self.focus)) else { return };
        let (anchor, was_collapsed) = (self.anchor.key(), self.is_collapsed());
        let (anchor_offset, focus_offset) = (self.anchor.offset(), self.focus.offset());
        dom::base_and_extent(&native, &focus_dom, focus_offset, &focus_dom, focus_offset);
        move_native(&native, "move", backward, step);
        let landed = native.get_range_at(0).ok().filter(|_| native.range_count() > 0);
        let Some(landed) = landed.map(|range| Points::of_range(&range)) else { return };
        let (Some(mut container), mut offset) = (landed.anchor, landed.anchor_offset) else { return };
        if step == Step::LineBoundary && dom::as_text(&container).is_some() {
            let node = dom::key_near(&container, editor.id()).filter(|node| node.is_decorator() && node.is_inline());
            if let Some(chip) = node.and_then(|node| editor.element_of(node)) {
                offset = if backward { 0 } else { chip.child_nodes().length() as i32 };
                container = chip.into();
            }
        }
        if was_collapsed && step == Step::Character && self.anchor.is_text() {
            let edge = if backward { 0 } else { anchor.text_size() };
            if anchor.is_unmergeable() && anchor_offset == edge {
                if let Some(sibling) = anchor.sibling(towards(backward)).filter(|sibling| sibling.is_text()) {
                    let offset = if backward { sibling.text_size() - 1 } else { 1 };
                    self.focus.set(sibling, offset, PointKind::Text);
                    return;
                }
            }
            let clamped = if container == anchor_dom {
                offset
            } else if anchor_offset != edge {
                edge
            } else {
                -1
            };
            if clamped >= 0 {
                if clamped != anchor_offset {
                    self.focus.set(anchor, clamped, PointKind::Text);
                }
                return;
            }
        }
        let (from, to) = ((Some(anchor_dom), anchor_offset), (Some(container), offset));
        let (from, to) = if backward { (to, from) } else { (from, to) };
        self.apply_dom_range(&Points { anchor: from.0, anchor_offset: from.1, focus: to.0, focus_offset: to.1 });
        self.set_dirty(true);
        if !self.shrink_to_root(backward) && backward {
            self.swap_points();
        }
    }

    fn is_right_to_left(&self) -> bool {
        let anchor = self.anchor.key();
        let element = if anchor.is_element() { Some(anchor) } else { anchor.parent() };
        let dom = element.and_then(|element| Active::editor()?.element_of(element));
        let style = dom.and_then(|dom| view::dom::window().get_computed_style(dom.unchecked_ref()).ok().flatten());
        style.is_some_and(|style| style.get_property_value("direction").is_ok_and(|value| value == "rtl"))
    }
    /// `$shouldOverrideDefaultCharacterSelection`: the browser would stop inside a chip or skip a block.
    pub fn must_move_itself(&self, backward: bool) -> bool {
        let caret = self.focus.caret(towards(backward != self.is_right_to_left()));
        if caret.can_extend() {
            return false;
        }
        let is_tab = |key: Key| key.is::<Tab>();
        if matches!(caret.at, At::Text(_)) && !is_tab(caret.origin) && caret.origin.is_unmergeable() {
            if caret.node().is_some_and(|sibling| sibling.is_text() && !is_tab(sibling)) {
                return true;
            }
        }
        for next in CaretRange::to_end(caret).carets() {
            if next.is_child() {
                return !next.origin.is_inline();
            }
            if !next.origin.is_element() {
                return next.origin.is_decorator();
            }
        }
        false
    }
    pub fn move_character(&self, extend: bool, backward: bool) {
        self.modify(extend, backward != self.is_right_to_left(), Step::Character);
    }
}

/// One word of a text that goes word by word.
fn remove_segment(node: Key, backward: bool, offset: i32) {
    let mut split: Vec<Wide> = Vec::new();
    let text = node.text_content();
    let mut start = 0;
    for at in 1..text.len() {
        if text.at(at).is_some_and(super::wide::is_space) {
            split.push(text.slice(start, at));
            start = at;
        }
    }
    split.push(text.tail(start));
    let (mut end, mut restore) = (0, Some(0));
    for at in 0..split.len() {
        let is_last = at == split.len() - 1;
        restore = Some(end);
        end += split[at].len();
        if (backward && end == offset) || end > offset || is_last {
            split.remove(at);
            if is_last {
                restore = None;
            }
            break;
        }
    }
    let rest = split.iter().fold(Wide::default(), |all, part| all.concat(part)).trim();
    if rest.is_empty() {
        node.remove(false);
    } else {
        node.set_text(rest);
        node.select(restore, restore);
    }
}

/// Everything (`$selectAll`).
pub fn select_all() -> RangeSel {
    let selection = update::selection().unwrap_or_else(|| ROOT.select(Some(0), Some(0)));
    selection.anchor.set(ROOT, 0, PointKind::Element);
    selection.focus.set(ROOT, ROOT.size(), PointKind::Element);
    super::normalize::selection(&selection);
    selection
}
