// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalSelection.ts

//! What is selected: two points, and the format the next text gets.

use super::caret::{At, Caret, CaretRange};
use super::node::{format, Key, ROOT};
use super::tree::Dir;
use super::update::{self, Active};
use super::wide::{Wide, WideBuf};
use super::{normalize, range};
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
                self.set(origin, super::caret::text_end(origin, caret.dir), PointKind::Text)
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
    fn is_current(&self) -> bool {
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
    fn set_look(&self, format: u32, style: &Rc<str>) {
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
        let nodes = self.nodes();
        let Some((first, last)) = nodes.first().copied().zip(nodes.last().copied()) else { return Wide::default() };
        let is_before = self.anchor.is_before(&self.focus);
        let (start, end) = if is_before { (&self.anchor, &self.focus) } else { (&self.focus, &self.anchor) };
        let place = |point: &Point| match point.kind() {
            PointKind::Element => {
                let node = point.key();
                if point.offset() != 0 && node.text_size() > 0 { node.text_size() } else { 0 }
            }
            PointKind::Text => point.offset(),
        };
        let (from, to) = (place(start), place(end));
        let (mut text, mut was_element) = (WideBuf::default(), true);
        for node in nodes {
            if node.is_element() && !node.is_inline() {
                if !was_element {
                    text.push_str("\n");
                }
                was_element = !node.is_empty();
                continue;
            }
            was_element = false;
            if node.is_text() {
                let mut part = node.text_content();
                if node == first {
                    if node != last || start.kind() == PointKind::Text || end.kind() == PointKind::Text || from != to {
                        part = if node == last { part.slice(from.min(to), from.max(to)) } else { part.tail(from) };
                    }
                } else if node == last {
                    part = part.head(to);
                }
                text.push(&part);
            } else if (node.is_decorator() || node.is_line_break()) && (node != last || !self.is_collapsed()) {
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
            let offset = super::caret::clamp_offset(point.key(), point.offset());
            if offset != point.offset() {
                point.set(point.key(), offset, PointKind::Text);
            }
        }
    }
    pub(super) fn clamp_quietly(&self, node: Key) {
        for point in self.points().into_iter().filter(|point| point.is_text() && point.key() == node) {
            point.put_quietly(super::caret::clamp_offset(node, point.offset()));
            self.forget_direction();
        }
    }
    /// The next text looks like what stands at the anchor now.
    pub(super) fn refresh_format(&self, previous_anchor: Key) {
        let anchor = self.anchor.key();
        if anchor == previous_anchor {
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

    pub fn remove_text(&self) {
        let was_current = self.is_current();
        let anchor = self.anchor.key();
        self.set_carets(range::remove_text(self.carets()));
        if self.is_collapsed() {
            self.refresh_format(anchor);
        }
        if was_current && !self.is_current() {
            update::set_selection(Some(self.clone()));
        }
    }
    pub fn insert_text(&self, text: impl Into<Wide>) {
        self.write_text(&text.into(), false);
    }
    pub(super) fn prepare_composition(&self) {
        self.write_text(&Wide::default(), true);
    }

    /// Gives an anchor between nodes a text to write in.
    fn enter_text(&self, format: u32, style: &Rc<str>) {
        let element = self.anchor.key();
        let child = element.child_at(self.anchor.offset());
        let text = Key::text("").set_format(format).set_style(style.clone());
        let was_collapsed = self.is_collapsed();
        match child {
            Some(child) if child.is::<super::node::Paragraph>() => {
                child.splice(0, 0, &[text]);
            }
            Some(child) => {
                let node = if element.is_root() { Key::paragraph().append(&[text]) } else { text };
                child.insert_before(node);
            }
            None if element.is_root() => {
                let last = element.last_child();
                match last.filter(|last| last.is_element() && !last.is_inline() && last.is_empty()) {
                    Some(last) => last.append(&[text]),
                    None => element.append(&[Key::paragraph().append(&[text])]),
                };
            }
            None => {
                element.append(&[text]);
            }
        }
        if was_collapsed && self.is_collapsed() {
            self.focus.set(text, 0, PointKind::Text);
        }
        self.anchor.set(text, 0, PointKind::Text);
    }

    fn write_text(&self, text: &Wide, composing: bool) {
        let (mut format, mut style) = (self.format(), self.style());
        if !self.is_collapsed() {
            let first = if self.focus.is_before(&self.anchor) { self.focus.key() } else { self.anchor.key() };
            if first.is_text() {
                (format, style) = (first.format(), first.style());
            }
            self.remove_text();
            self.set_look(format, &style);
            if text.is_empty() && !composing {
                return;
            }
            if update::composition_key().is_none() {
                if !self.anchor.is_text() {
                    self.enter_text(format, &style);
                }
                return self.write_beside(text, format, &style);
            }
        }
        if !self.anchor.is_text() {
            self.enter_text(format, &style);
        }
        let (node, offset) = (self.anchor.key(), self.anchor.offset());
        let Some(parent) = node.parent() else { return };
        let size = node.text_size();
        let no_text_before = || !node.can_insert_text_before() || (!parent.can_insert_text_before() && node.prev().is_none());
        let no_text_after = || !node.can_insert_text_after() || (!parent.can_insert_text_after() && node.next().is_none());
        if node.is_token_or_segmented() || (offset == 0 && no_text_before()) || (offset == size && no_text_after()) {
            return self.write_elsewhere(node, parent, text, composing, format, &style);
        }
        if text.is_empty() && !composing {
            return;
        }
        if node.format() != format || node.style() != style {
            if !node.text_content().is_empty() {
                return self.write_beside(text, format, &style);
            }
            node.set_format(format).set_style(style);
        }
        node.splice_text(offset, 0, text, true);
        if node.is_composing() && self.anchor.is_text() {
            self.anchor.set(self.anchor.key(), self.anchor.offset() - text.len(), PointKind::Text);
        }
    }

    /// The text at the anchor takes none here.
    fn write_elsewhere(&self, node: Key, parent: Key, text: &Wide, composing: bool, format: u32, style: &Rc<str>) {
        let (offset, size) = (self.anchor.offset(), node.text_size());
        if node.is_segmented() && offset != 0 && offset != size {
            if update::composition_key().is_some() {
                node.set_mode(super::node::Mode::Normal).set_format(format).set_style(style.clone());
                if let Some(editor) = Active::editor() {
                    editor.0.input.composed_segmented.set(Some(node));
                }
            } else {
                let plain = Key::text(node.text_content()).set_format(format).set_style(style.clone());
                plain.set_unmergeable(node.is_unmergeable());
                let was_current = self.is_current();
                node.replace(plain, false);
                self.set_text_range(plain, offset, plain, offset);
                if was_current && !self.is_current() {
                    update::set_selection(Some(self.clone()));
                }
            }
            if !text.is_empty() || composing {
                self.write_text(text, composing);
            }
            return;
        }
        if text.is_empty() && !composing {
            return;
        }
        if offset == 0 || offset == size {
            let before = offset == 0;
            let dir = if before { Dir::Previous } else { Dir::Next };
            let sibling = node.sibling(dir).filter(|sibling| {
                let takes = if before { sibling.can_insert_text_after() } else { sibling.can_insert_text_before() };
                sibling.is_text() && takes && !sibling.is_token_or_segmented()
            });
            let target = sibling.unwrap_or_else(|| {
                let target = Key::text("").set_format(format).set_style(style.clone());
                let fits = if before { parent.can_insert_text_before() } else { parent.can_insert_text_after() };
                Caret::sibling(if fits { node } else { parent }, dir).insert(target);
                target
            });
            let at = if before { None } else { Some(0) };
            target.select(at, at);
            return self.write_text(text, composing);
        }
        let new = Key::text(text.clone()).set_format(format).set_style(style.clone());
        node.replace(new, false);
        new.select(None, None);
    }

    /// `$insertTextAtPoint`: as a text of its own.
    fn write_beside(&self, text: &Wide, format: u32, style: &Rc<str>) {
        let (node, offset) = (self.anchor.key(), self.anchor.offset());
        let new = Key::text(text.clone()).set_format(format).set_style(style.clone());
        let Some(parent) = node.parent() else { return };
        let before = offset == 0;
        let at_edge = before || offset == node.text_size();
        let dir = if before { Dir::Previous } else { Dir::Next };
        let takes = if before { parent.can_insert_text_before() } else { parent.can_insert_text_after() };
        if at_edge && parent.is_inline() && node.sibling(dir).is_none() && !takes {
            Caret::sibling(parent, dir).insert(new);
        } else {
            let origin = if at_edge { node } else { node.split_text(&[offset]).first().copied().unwrap_or(node) };
            origin.insert_sibling(dir, new, false);
        }
        if node.text_content().is_empty() && node.is_attached() {
            node.remove(false);
        }
        new.select_end();
        if new.is_composing() && self.anchor.is_text() {
            self.anchor.set(self.anchor.key(), self.anchor.offset() - text.len(), PointKind::Text);
        }
    }

    /// Text with its line breaks and tabs as nodes.
    pub fn insert_raw_text(&self, text: &Wide) {
        self.insert_nodes(&nodes_from_raw_text(text));
    }

    /// Puts inline nodes in place of what is selected.
    pub fn insert_nodes(&self, nodes: &[Key]) {
        let Some(last) = nodes.last().copied() else { return };
        if !self.is_collapsed() {
            self.remove_text();
        }
        if !self.anchor.is_text() && self.anchor.key().is_root() {
            let paragraph = Key::paragraph();
            paragraph.append(nodes);
            ROOT.splice(self.anchor.offset(), 0, &[paragraph]);
            if let Some(node) = paragraph.last_descendant() {
                node.select_end();
            }
            return;
        }
        let (container, index) = self.split_block(true);
        container.splice(index, 0, nodes);
        last.select_end();
    }
    pub fn insert_line_break(&self, stay_before: bool) {
        let line_break = Key::line_break();
        self.insert_nodes(&[line_break]);
        if let Some(parent) = line_break.parent().filter(|_| stay_before) {
            let index = Some(line_break.index());
            parent.select(index, index);
        }
    }
    /// `insertParagraph()`: what follows goes to a new block.
    pub fn insert_paragraph(&self) -> Option<Key> {
        if !self.is_collapsed() {
            self.remove_text();
        }
        if !self.anchor.is_text() && self.anchor.key().is_root() {
            let paragraph = Key::paragraph();
            ROOT.splice(self.anchor.offset(), 0, &[paragraph]);
            paragraph.select(None, None);
            return Some(paragraph);
        }
        let (_, index) = self.split_block(false);
        let block = self.anchor.key().nearest(Key::is_block)?;
        let rest: Vec<Key> = std::iter::successors(block.child_at(index), |key| key.next()).collect();
        let new = block.class()?.insert_new_after(block, self)?;
        new.append(&rest);
        new.select_start();
        Some(new)
    }

    /// `$removeTextAndSplitBlock`: the block the anchor is in, and the index where it was cut.
    fn split_block(&self, stop_at_unsplittable: bool) -> (Key, i32) {
        let current = update::selection();
        let anchor = current.as_ref().map_or(&self.anchor, |selection| &selection.anchor);
        let (mut node, mut offset) = (anchor.key(), anchor.offset());
        while !node.is_block() {
            let previous = node;
            (node, offset) = split_at(node, offset, stop_at_unsplittable);
            if node == previous {
                break;
            }
        }
        (node, offset)
    }
}

fn split_at(node: Key, offset: i32, stop_at_unsplittable: bool) -> (Key, i32) {
    let Some(parent) = node.parent() else {
        let paragraph = Key::paragraph();
        ROOT.append(&[paragraph]);
        paragraph.select(None, None);
        return (ROOT, 0);
    };
    if node.is_text() {
        return match node.split_text(&[offset]).first() {
            Some(first) => (parent, first.index() + (offset != 0) as i32),
            None => (parent, node.index()),
        };
    }
    if !node.is_element() || offset == 0 {
        return (parent, node.index());
    }
    if let Some(first) = node.child_at(offset) {
        let place = (node, offset, PointKind::Element);
        let at = RangeSel::new(place, place, 0, "".into());
        match node.class().and_then(|class| class.insert_new_after(node, &at)) {
            Some(new) => {
                let rest: Vec<Key> = std::iter::once(first).chain(first.next_siblings()).collect();
                new.append(&rest);
            }
            None if stop_at_unsplittable => return (node, offset),
            None => {}
        }
    }
    (parent, node.index() + 1)
}

pub fn nodes_from_raw_text(text: &Wide) -> Vec<Key> {
    let mut nodes = Vec::new();
    let (units, mut start, mut at) = (text.units(), 0, 0);
    while at <= units.len() {
        let unit = units.get(at).copied();
        let breaks = unit == Some(10) || (unit == Some(13) && units.get(at + 1) == Some(&10));
        if unit.is_some() && !breaks && unit != Some(9) {
            at += 1;
            continue;
        }
        if at > start {
            nodes.push(Key::text(Wide::from_units(&units[start..at])));
        }
        match unit {
            Some(9) => nodes.push(Key::tab()),
            Some(_) => nodes.push(Key::line_break()),
            None => break,
        }
        at += if unit == Some(13) { 2 } else { 1 };
        start = at;
    }
    nodes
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

pub(super) fn normalize_points(selection: &RangeSel) {
    normalize::selection(selection);
}
