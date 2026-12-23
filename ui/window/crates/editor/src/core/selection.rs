// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalSelection.ts

//! What is selected: two points, and the format the next text gets.

use super::caret::{At, Caret, CaretRange};
use super::node::{format, Key, ROOT};
use super::tree::Dir;
use super::update::{self, Active};
use super::wide::{Wide, WideBuf};
use super::{caret, range};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub use super::dom_selection::from_page;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointKind {
    Element,
    Text,
}

/// One end of a selection. A clone is the same end.
#[derive(Clone)]
pub struct Point(Rc<PointInner>);
struct PointInner {
    at: Cell<(Key, i32, PointKind)>,
    selection: Weak<Inner>,
}

/// Compares where they stand.
impl PartialEq for Point {
    fn eq(&self, other: &Self) -> bool {
        self.0.at.get() == other.0.at.get()
    }
}
impl std::fmt::Debug for Point {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.at.get().fmt(f)
    }
}

#[derive(Clone, Debug)]
pub struct RangeSel(Rc<Inner>);
#[derive(Debug)]
pub struct Inner {
    pub anchor: Point,
    pub focus: Point,
    format: Cell<u32>,
    style: RefCell<Rc<str>>,
    dirty: Cell<bool>,
    backward: Cell<Option<bool>>,
}
impl std::ops::Deref for RangeSel {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}
impl PartialEq for RangeSel {
    fn eq(&self, other: &Self) -> bool {
        self.anchor == other.anchor
            && self.focus == other.focus
            && self.format == other.format
            && self.style == other.style
    }
}

impl Point {
    pub fn key(&self) -> Key {
        self.0.at.get().0
    }
    pub fn offset(&self) -> i32 {
        self.0.at.get().1
    }
    pub fn kind(&self) -> PointKind {
        self.0.at.get().2
    }
    pub fn is_text(&self) -> bool {
        self.kind() == PointKind::Text
    }
    pub(super) fn place(&self) -> (Key, i32, PointKind) {
        self.0.at.get()
    }
    /// Only while the selection is not yet, or no longer, to be told.
    fn put_quietly(&self, offset: i32) {
        let (key, _, kind) = self.place();
        self.0.at.set((key, offset, kind));
    }
    pub fn set(&self, key: Key, offset: i32, kind: PointKind) {
        let old = self.key();
        self.0.at.set((key, offset, kind));
        if update::is_read_only() {
            return;
        }
        if update::composition_key() == Some(old) {
            update::set_composition_key(Some(key));
        }
        if let Some(selection) = self.0.selection.upgrade() {
            selection.backward.set(None);
            selection.dirty.set(true);
        }
    }
    pub(super) fn set_place(&self, place: (Key, i32, PointKind)) {
        self.set(place.0, place.1, place.2);
    }
    pub(super) fn set_if_changed(&self, key: Key, offset: i32, kind: PointKind) {
        if self.place() != (key, offset, kind) {
            self.set(key, offset, kind);
        }
    }
    pub(super) fn take_place_of(&self, other: (Key, i32, PointKind)) {
        self.set_if_changed(other.0, other.1, other.2);
    }
    pub fn caret(&self, dir: Dir) -> Caret {
        match self.kind() {
            PointKind::Text => Caret::text(self.key(), dir, self.offset()),
            PointKind::Element => Caret::at_index(self.key(), self.offset(), dir),
        }
    }
    pub fn set_caret(&self, caret: Caret) {
        let origin = caret.origin;
        let is_next = caret.dir == Dir::Next;
        match caret.at {
            At::Text(offset) => self.set(origin, offset, PointKind::Text),
            At::Sibling if origin.is_text() => {
                self.set(origin, caret::text_end(origin, caret.dir), PointKind::Text)
            }
            At::Sibling => {
                self.set(origin.parent().unwrap_or(ROOT), origin.index() + is_next as i32, PointKind::Element)
            }
            At::Child => self.set(origin, if is_next { 0 } else { origin.size() }, PointKind::Element),
        }
    }
    pub fn is_before(&self, other: &Point) -> bool {
        if self.key() == other.key() {
            return self.offset() < other.offset();
        }
        self.caret(Dir::Next).normalized().order(other.caret(Dir::Next).normalized()).is_lt()
    }
    /// Its node goes: to the end of the one before, the start of the one after, or the place itself.
    pub(super) fn move_to_sibling(&self, node: Key, parent: Key, prev: Option<Key>, next: Option<Key>) {
        match prev.or(next).filter(|sibling| sibling.is_text() || sibling.is_element()) {
            Some(sibling) => {
                let is_text = sibling.is_text();
                let end = if is_text { sibling.text_size() } else { sibling.size() };
                let kind = if is_text { PointKind::Text } else { PointKind::Element };
                self.set(sibling, if prev.is_none() { 0 } else { end }, kind);
            }
            None => {
                let index = node.index();
                self.set(parent, if index == -1 { parent.size() } else { index }, PointKind::Element);
            }
        }
    }
    /// `$moveSelectionPointToEnd`.
    pub(super) fn move_to_end_of(&self, node: Key) {
        let last = node.last_descendant().filter(|last| last.is_element() || last.is_text());
        let node = last.unwrap_or(node);
        let offset = self.offset();
        if node.is_text() {
            return self.set(node, offset.min(node.text_size()), PointKind::Text);
        }
        if node.is_element() {
            return self.set(node, offset, PointKind::Element);
        }
        match (node.next().filter(|next| next.is_text()), node.parent()) {
            (Some(next), _) => self.set(next, 0, PointKind::Text),
            (None, Some(parent)) => self.set(parent, node.index() + 1, PointKind::Element),
            _ => self.set(node, offset, PointKind::Element),
        }
    }
}

impl RangeSel {
    pub fn new(anchor: (Key, i32, PointKind), focus: (Key, i32, PointKind), format: u32, style: Rc<str>) -> Self {
        Self(Rc::new_cyclic(|selection| {
            let point = |at| Point(Rc::new(PointInner { at: Cell::new(at), selection: selection.clone() }));
            Inner {
                anchor: point(anchor),
                focus: point(focus),
                format: Cell::new(format),
                style: RefCell::new(style),
                dirty: Cell::new(false),
                backward: Cell::new(None),
            }
        }))
    }
    /// `$createRangeSelection()`.
    pub fn at_root() -> Self {
        let place = (ROOT, 0, PointKind::Element);
        Self::new(place, place, 0, "".into())
    }
    /// Becomes the selection.
    pub(super) fn make(anchor: Key, from: i32, focus: Key, to: i32, kind: PointKind) -> Self {
        let selection = Self::new((anchor, from, kind), (focus, to, kind), 0, "".into());
        selection.set_dirty(true);
        Active::state().set_selection(Some(selection.clone()));
        selection
    }
    pub fn copy(&self) -> Self {
        Self::new(self.anchor.place(), self.focus.place(), self.format(), self.style())
    }
    pub fn is_same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub(super) fn is_current(&self) -> bool {
        update::selection().is_some_and(|current| current.is_same(self))
    }
    pub fn points(&self) -> [Point; 2] {
        [self.anchor.clone(), self.focus.clone()]
    }
    /// The one that comes first in the text, then the other.
    pub fn in_order(&self) -> (Point, Point) {
        let (anchor, focus) = (self.anchor.clone(), self.focus.clone());
        if self.is_backward() {
            (focus, anchor)
        } else {
            (anchor, focus)
        }
    }
    pub fn format(&self) -> u32 {
        self.0.format.get()
    }
    pub fn style(&self) -> Rc<str> {
        self.0.style.borrow().clone()
    }
    pub fn set_format(&self, format: u32) {
        self.0.format.set(format);
        self.set_dirty(true);
    }
    pub fn set_style(&self, style: Rc<str>) {
        *self.0.style.borrow_mut() = style;
        self.set_dirty(true);
    }
    pub(super) fn set_look(&self, format: u32, style: &Rc<str>) {
        self.0.format.set(format);
        *self.0.style.borrow_mut() = style.clone();
    }
    pub fn is_dirty(&self) -> bool {
        self.0.dirty.get()
    }
    pub fn set_dirty(&self, dirty: bool) {
        self.0.dirty.set(dirty);
    }
    pub(super) fn forget_direction(&self) {
        self.0.backward.set(None);
    }
    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.focus
    }
    pub fn is_backward(&self) -> bool {
        if let Some(backward) = self.0.backward.get() {
            return backward;
        }
        let backward = self.focus.is_before(&self.anchor);
        if !update::is_read_only() {
            self.0.backward.set(Some(backward));
        }
        backward
    }
    pub fn carets(&self) -> CaretRange {
        let (anchor, focus) = (self.anchor.caret(Dir::Next), self.focus.caret(Dir::Next));
        let dir = if anchor.order(focus).is_le() { Dir::Next } else { Dir::Previous };
        CaretRange::new(anchor.towards(dir), focus.towards(dir))
    }
    pub fn set_carets(&self, range: CaretRange) {
        self.anchor.set_caret(range.anchor);
        self.focus.set_caret(range.focus);
    }
    pub fn nodes(&self) -> Vec<Key> {
        range::nodes(self.carets())
    }
    pub fn text(&self) -> Wide {
        let slices = self.carets().text_slices();
        let (mut text, mut was_element) = (WideBuf::default(), true);
        for node in self.nodes() {
            if node.is_element() && !node.is_inline() {
                if !was_element {
                    text.push_str("\n");
                }
                was_element = !node.is_empty();
                continue;
            }
            was_element = false;
            if node.is_text() {
                let slice = slices.iter().flatten().find(|slice| slice.caret.origin == node);
                let (from, to) = slice.map_or((0, node.text_size()), |slice| slice.ends());
                text.push(&node.text_content().slice(from, to));
            } else if node.is_decorator() || node.is_line_break() {
                text.push(&node.text_content());
            }
        }
        text.done()
    }
    pub fn set_text_range(&self, anchor: Key, from: i32, focus: Key, to: i32) {
        self.anchor.set(anchor, from, PointKind::Text);
        self.focus.set(focus, to, PointKind::Text);
    }
    pub(super) fn touches(&self, parent: Key) -> bool {
        self.anchor.key() == parent || self.focus.key() == parent
    }
    /// A child was put in at `index` (or taken out): the places after it move along.
    pub(super) fn children_changed(&self, parent: Key, index: i32, times: i32) {
        if !self.touches(parent) {
            return;
        }
        for point in self.points() {
            let offset = point.offset();
            if point.key() == parent && ((index <= offset && times > 0) || (index < offset && times < 0)) {
                point.set(parent, (offset + times).max(0), PointKind::Element);
            }
            let node = point.key();
            if node.is_element() {
                let size = node.size();
                let at_end = point.offset() >= size;
                let child = node.child_at(if at_end { size - 1 } else { point.offset() });
                if let Some(child) = child.filter(|child| child.is_text()) {
                    point.set(child, if at_end { child.text_size() } else { 0 }, PointKind::Text);
                }
            }
        }
    }
    /// Points past the end of a text go to its end.
    pub(super) fn clamp(&self) {
        for point in self.points().into_iter().filter(|point| point.is_text() && point.key().is_text()) {
            let offset = caret::clamp_offset(point.key(), point.offset());
            if offset != point.offset() {
                point.set(point.key(), offset, PointKind::Text);
            }
        }
    }
    pub(super) fn clamp_quietly(&self, node: Key) {
        for point in self.points().into_iter().filter(|point| point.is_text() && point.key() == node) {
            point.put_quietly(caret::clamp_offset(node, point.offset()));
            self.forget_direction();
        }
    }
    /// The next text looks like what stands at the anchor now.
    pub(super) fn refresh_format(&self, previous_anchor: Option<Key>) {
        let anchor = self.anchor.key();
        if Some(anchor) == previous_anchor {
            return;
        }
        let (format, style) = if anchor.is_text() {
            (anchor.format(), anchor.style())
        } else {
            (anchor.text_format(), anchor.text_style())
        };
        if self.format() != format || self.style() != style {
            self.set_look(format, &style);
            self.set_dirty(true);
        }
    }
}

/// `toggleTextFormatType`, for one flag of [`format`].
pub fn toggle_format(now: u32, flag: u32) -> u32 {
    let new = now ^ flag;
    match flag {
        format::SUBSCRIPT => new & !format::SUPERSCRIPT,
        format::SUPERSCRIPT => new & !format::SUBSCRIPT,
        _ => new,
    }
}
