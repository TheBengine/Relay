// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalNode.ts, nodes/LexicalElementNode.ts and caret/LexicalCaretTree.ts

//! Reading nodes and changing where they sit.

use super::editor::Dirt;
use super::node::{Body, Class, ElementBody, Key, LineBreak, Mode, NodeData, Paragraph, Root, Shape, Tab, Text, TextBody, ROOT};
use super::selection::{Point, PointKind, RangeSel};
use super::update::{self, Active};
use super::wide::{Wide, WideBuf};
use std::cell::Cell;
use std::rc::Rc;

thread_local! {
    static KEYS: Cell<u32> = const { Cell::new(1) };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Next,
    Previous,
}
impl Dir {
    pub fn flip(self) -> Dir {
        match self {
            Dir::Next => Dir::Previous,
            Dir::Previous => Dir::Next,
        }
    }
}

/// Making nodes.
impl Key {
    pub fn create(class: impl Class, body: Body) -> Key {
        Key::create_rc(Rc::new(class), body)
    }
    pub fn create_rc(class: Rc<dyn Class>, body: Body) -> Key {
        let key = Key(KEYS.replace(KEYS.get() + 1));
        let is_element = matches!(body, Body::Element(_));
        let node = NodeData { key, parent: None, prev: None, next: None, class, body };
        Active::state().0.nodes.borrow_mut().insert(key, Rc::new(node));
        if let Some(editor) = Active::editor() {
            if is_element {
                editor.0.dirty_elements.borrow_mut().insert(key, true);
            } else {
                editor.0.dirty_leaves.borrow_mut().insert(key);
            }
            if editor.0.dirt.get() == Dirt::None {
                editor.0.dirt.set(Dirt::Some);
            }
        }
        key
    }
    pub fn create_element(class: impl Class) -> Key {
        Key::create(class, Body::Element(ElementBody::default()))
    }
    pub fn create_text(class: impl Class, text: impl Into<Wide>) -> Key {
        Key::create(class, Body::Text(TextBody { text: text.into(), ..TextBody::default() }))
    }
    pub fn paragraph() -> Key {
        Key::create_element(Paragraph)
    }
    pub fn text(text: impl Into<Wide>) -> Key {
        Key::create_text(Text, text)
    }
    pub fn line_break() -> Key {
        Key::create(LineBreak, Body::Leaf)
    }
    pub fn tab() -> Key {
        let body = TextBody { text: "\t".into(), unmergeable: true, ..TextBody::default() };
        Key::create(Tab, Body::Text(body))
    }
}

/// Reading.
impl Key {
    pub fn get(self) -> Option<Rc<NodeData>> {
        Active::state().node(self)
    }
    pub fn exists(self) -> bool {
        Active::state().has(self)
    }
    pub(super) fn read<R: Default>(self, f: impl FnOnce(&NodeData) -> R) -> R {
        self.get().map(|node| f(&node)).unwrap_or_default()
    }
    pub fn kind(self) -> &'static str {
        self.get().map_or("", |node| node.class.kind())
    }
    pub fn class(self) -> Option<Rc<dyn Class>> {
        self.get().map(|node| node.class.clone())
    }
    /// Its own fields, if it is that kind of node.
    pub fn with<T: Class, R>(self, f: impl FnOnce(&T) -> R) -> Option<R> {
        self.get()?.class_as::<T>().map(f)
    }
    pub fn is<T: Class>(self) -> bool {
        self.with::<T, _>(|_| ()).is_some()
    }
    fn shape(self) -> Option<Shape> {
        self.get().map(|node| node.class.shape())
    }
    pub fn is_element(self) -> bool {
        self.shape() == Some(Shape::Element)
    }
    pub fn is_text(self) -> bool {
        self.shape() == Some(Shape::Text)
    }
    pub fn is_decorator(self) -> bool {
        self.shape() == Some(Shape::Decorator)
    }
    pub fn is_line_break(self) -> bool {
        self.shape() == Some(Shape::LineBreak)
    }
    pub fn is_root(self) -> bool {
        self.is::<Root>()
    }
    pub fn is_inline(self) -> bool {
        self.read(|node| node.class.is_inline())
    }
    pub fn can_be_empty(self) -> bool {
        self.read(|node| node.class.can_be_empty())
    }
    pub fn can_insert_text_before(self) -> bool {
        self.read(|node| node.class.can_insert_text_before())
    }
    pub fn can_insert_text_after(self) -> bool {
        self.read(|node| node.class.can_insert_text_after())
    }
    /// `INTERNAL_$isBlock`: a paragraph and its like.
    pub fn is_block(self) -> bool {
        if self.is_decorator() {
            return !self.is_inline();
        }
        if !self.is_element() || self.is_root() || self.is_inline() || !self.can_be_empty() {
            return false;
        }
        self.first_child().is_none_or(|child| child.is_inline())
    }
    pub fn is_attached(self) -> bool {
        let state = Active::state();
        let nodes = state.0.nodes.borrow();
        let mut key = self;
        while key != ROOT {
            match nodes.get(&key).and_then(|node| node.parent) {
                Some(parent) => key = parent,
                None => return false,
            }
        }
        true
    }
    pub fn parent(self) -> Option<Key> {
        self.read(|node| node.parent).filter(|key| key.exists())
    }
    pub fn parents(self) -> Vec<Key> {
        std::iter::successors(self.parent(), |key| key.parent()).collect()
    }
    pub fn next(self) -> Option<Key> {
        self.read(|node| node.next)
    }
    pub fn prev(self) -> Option<Key> {
        self.read(|node| node.prev)
    }
    pub fn sibling(self, dir: Dir) -> Option<Key> {
        match dir {
            Dir::Next => self.next(),
            Dir::Previous => self.prev(),
        }
    }
    pub fn first_child(self) -> Option<Key> {
        self.read(|node| node.element().and_then(|body| body.first))
    }
    pub fn last_child(self) -> Option<Key> {
        self.read(|node| node.element().and_then(|body| body.last))
    }
    /// How many children.
    pub fn size(self) -> i32 {
        self.read(|node| node.element().map_or(0, |body| body.size))
    }
    pub fn is_empty(self) -> bool {
        self.size() == 0
    }
    pub fn children(self) -> Vec<Key> {
        let state = Active::state();
        let nodes = state.0.nodes.borrow();
        let first = nodes.get(&self).and_then(|node| node.element()).and_then(|body| body.first);
        std::iter::successors(first, |key| nodes.get(key).and_then(|node| node.next)).collect()
    }
    pub fn next_siblings(self) -> Vec<Key> {
        std::iter::successors(self.next(), |key| key.next()).collect()
    }
    pub fn child_at(self, index: i32) -> Option<Key> {
        let size = self.size();
        if index < 0 || index >= size {
            return None;
        }
        if index < size / 2 {
            std::iter::successors(self.first_child(), |key| key.next()).nth(index as usize)
        } else {
            std::iter::successors(self.last_child(), |key| key.prev()).nth((size - 1 - index) as usize)
        }
    }
    /// Its place among its parent's children; -1 without a parent.
    pub fn index(self) -> i32 {
        if self.parent().is_none() {
            return -1;
        }
        std::iter::successors(self.prev(), |key| key.prev()).count() as i32
    }
    pub fn first_descendant(self) -> Option<Key> {
        let mut node = self.first_child()?;
        while let Some(child) = node.first_child() {
            node = child;
        }
        Some(node)
    }
    pub fn last_descendant(self) -> Option<Key> {
        let mut node = self.last_child()?;
        while let Some(child) = node.last_child() {
            node = child;
        }
        Some(node)
    }
    pub fn all_texts(self) -> Vec<Key> {
        let mut all = Vec::new();
        for child in self.children() {
            if child.is_text() {
                all.push(child);
            }
            all.extend(child.all_texts());
        }
        all
    }
    pub fn is_in(self, ancestor: Key) -> bool {
        self.parents().contains(&ancestor)
    }
    /// The nearest, this one included, that fits; never the root.
    pub fn nearest(self, fits: impl Fn(Key) -> bool) -> Option<Key> {
        std::iter::successors(Some(self), |key| key.parent()).take_while(|key| !key.is_root()).find(|key| fits(*key))
    }
    /// The one of the root's children it lies in.
    pub fn top_level(self) -> Option<Key> {
        std::iter::successors(Some(self), |key| key.parent()).find(|key| key.parent().is_some_and(Key::is_root))
    }
    pub fn text_content(self) -> Wide {
        let Some(node) = self.get() else { return Wide::default() };
        if let Some(text) = node.class.text_content() {
            return text;
        }
        match &node.body {
            Body::Text(body) => body.text.clone(),
            Body::Leaf => Wide::default(),
            Body::Element(_) => {
                let mut text = WideBuf::default();
                for child in self.children() {
                    text.push(&child.text_content());
                    if child.is_element() && child.next().is_some() && !child.is_inline() {
                        text.push_str("\n\n");
                    }
                }
                text.done()
            }
        }
    }
    pub fn text_size(self) -> i32 {
        self.text_content().len()
    }
    pub fn text_format(self) -> u32 {
        self.read(|node| node.element().map_or(0, |body| body.text_format))
    }
    pub fn text_style(self) -> Rc<str> {
        self.read(|node| node.element().map(|body| body.text_style.clone()).unwrap_or_default())
    }
}

/// Writing.
impl Key {
    /// `getWritable()`: the node changes, or is to be drawn again.
    pub fn write(self, f: impl FnOnce(&mut NodeData)) -> Key {
        if update::is_read_only() {
            update::warn("The text field was changed while it was only to be read.");
            return self;
        }
        let state = Active::state();
        if let Some(node) = state.0.nodes.borrow_mut().get_mut(&self) {
            f(Rc::make_mut(node));
        }
        self.note_dirty();
        self
    }
    pub fn mark_dirty(self) {
        self.write(|_| {});
    }
    pub fn set_class(self, class: impl Class) -> Key {
        self.write(|node| node.class = Rc::new(class))
    }
    /// Changes its own fields.
    pub fn change<T: Class + Clone>(self, f: impl FnOnce(&mut T)) -> Key {
        let Some(mut class) = self.with::<T, _>(T::clone) else { return self };
        f(&mut class);
        self.set_class(class)
    }
    /// `internalMarkNodeAsDirty`.
    fn note_dirty(self) {
        let (Some(editor), state) = (Active::editor(), Active::state()) else { return };
        let nodes = state.0.nodes.borrow();
        let Some(node) = nodes.get(&self) else { return };
        let mut elements = editor.0.dirty_elements.borrow_mut();
        let mut parent = node.parent;
        while let Some(key) = parent.filter(|key| !elements.contains_key(key)) {
            let Some(node) = nodes.get(&key) else { break };
            elements.insert(key, false);
            parent = node.parent;
        }
        if editor.0.dirt.get() == Dirt::None {
            editor.0.dirt.set(Dirt::Some);
        }
        if node.element().is_some() {
            elements.insert(self, true);
        } else {
            editor.0.dirty_leaves.borrow_mut().insert(self);
        }
    }
    pub(super) fn mark_siblings_dirty(self) {
        for key in [self.prev(), self.next()].into_iter().flatten() {
            key.note_dirty();
        }
    }
    fn write_element(self, f: impl FnOnce(&mut ElementBody)) -> Key {
        self.write(|node| {
            if let Body::Element(body) = &mut node.body {
                f(body);
            }
        })
    }
    pub fn set_text_format(self, format: u32) {
        self.write_element(|body| body.text_format = format);
    }
    pub fn set_text_style(self, style: Rc<str>) {
        self.write_element(|body| body.text_style = style);
    }

    fn link(parent: Key, prev: Option<Key>, next: Option<Key>) {
        match prev {
            Some(prev) => prev.write(|node| node.next = next),
            None => parent.write_element(|body| body.first = next),
        };
        match next {
            Some(next) => next.write(|node| node.prev = prev),
            None => parent.write_element(|body| body.last = prev),
        };
    }
    fn insert_between(self, parent: Key, prev: Option<Key>, next: Option<Key>) {
        Key::link(parent, prev, Some(self));
        Key::link(parent, Some(self), next);
        self.write(|node| (node.parent, node.prev, node.next) = (Some(parent), prev, next));
    }
    /// Takes it out of its parent, whatever the selection says.
    pub(super) fn detach(self) {
        let Some(parent) = self.parent() else { return };
        let (prev, next) = (self.prev(), self.next());
        // Before it is loose, so that the way up is marked as changed.
        self.mark_dirty();
        Key::link(parent, prev, next);
        self.write(|node| (node.parent, node.prev, node.next) = (None, None, None));
        parent.write_element(|body| body.size -= 1);
    }
    /// Also moves the selection's places in the parent; returns the points that stood right after it.
    fn detach_with(self, selection: Option<&RangeSel>) -> Vec<Point> {
        let found = selection.zip(self.parent()).filter(|(selection, parent)| selection.touches(*parent));
        let Some((selection, parent)) = found else {
            self.detach();
            if let Some(selection) = selection {
                selection.forget_direction();
            }
            return Vec::new();
        };
        let index = self.index();
        let after = |point: &Point| {
            point.kind() == PointKind::Element && point.key() == parent && point.offset() == index + 1
        };
        let points = selection.points().into_iter().filter(after).collect();
        selection.is_backward();
        self.detach();
        selection.children_changed(parent, index, -1);
        selection.forget_direction();
        points
    }

    pub fn remove(self, keep_empty_parent: bool) {
        self.remove_with(true, keep_empty_parent);
    }
    fn remove_with(self, restore: bool, keep_empty_parent: bool) {
        let Some(parent) = self.parent() else { return };
        let selection = update::selection();
        let mut moved = false;
        if let Some(selection) = &selection {
            if self.is_element() {
                for point in selection.points().into_iter().filter(|point| point.key().is_in(self)) {
                    point.set(self, 0, PointKind::Element);
                }
            }
            if restore {
                for point in selection.points().into_iter().filter(|point| point.key() == self) {
                    point.move_to_sibling(self, parent, self.prev(), self.next());
                    moved = true;
                }
            }
        }
        self.detach_with(selection.as_ref().filter(|_| restore && !moved));
        if !keep_empty_parent && !parent.is_root() && !parent.can_be_empty() && parent.is_empty() {
            parent.remove_with(restore, false);
        }
        if restore && selection.is_some() && parent.is_root() && parent.is_empty() {
            parent.select_end();
        }
    }
    pub fn clear(self) {
        self.mark_dirty();
        self.children().into_iter().for_each(|child| child.remove(false));
    }
    /// `replace()`; returns the new one.
    pub fn replace(self, with: Key, take_children: bool) -> Key {
        let selection = update::selection().map(|selection| selection.copy());
        let Some(parent) = self.parent() else { return with };
        with.detach_with(selection.as_ref());
        let (prev, next) = (self.prev(), self.next());
        self.remove_with(false, true);
        with.insert_between(parent, prev, next);
        parent.write_element(|body| body.size += 1);
        let before = with.size();
        if take_children {
            with.splice(before, 0, &self.children());
        }
        if let Some(selection) = selection {
            update::set_selection(Some(selection.clone()));
            for point in selection.points().into_iter().filter(|point| point.key() == self) {
                if take_children && point.kind() == PointKind::Element {
                    point.set(with, before + point.offset(), PointKind::Element);
                } else {
                    point.move_to_end_of(with);
                }
            }
        }
        if update::composition_key() == Some(self) {
            update::set_composition_key(Some(with));
        }
        with
    }
    pub fn insert_after(self, node: Key) -> Key {
        self.insert_sibling(Dir::Next, node, true)
    }
    pub fn insert_before(self, node: Key) -> Key {
        self.insert_sibling(Dir::Previous, node, true)
    }
    pub fn insert_sibling(self, dir: Dir, node: Key, restore: bool) -> Key {
        let selection = update::selection().filter(|_| restore);
        let is_next = dir == Dir::Next;
        self.mark_dirty();
        node.mark_dirty();
        let points = node.detach_with(selection.as_ref());
        let Some(parent) = self.parent() else { return node };
        let touched = selection.filter(|selection| !(points.is_empty() || !is_next) || selection.touches(parent));
        let index = self.index() + is_next as i32;
        if is_next {
            node.insert_between(parent, Some(self), self.next());
        } else {
            node.insert_between(parent, self.prev(), Some(self));
        }
        parent.write_element(|body| body.size += 1);
        if let Some(selection) = touched {
            selection.children_changed(parent, index, 1);
            if is_next {
                points.iter().for_each(|point| point.set(parent, index + 1, PointKind::Element));
            }
        }
        node
    }
    pub fn append(self, nodes: &[Key]) -> Key {
        self.splice(self.size(), 0, nodes)
    }
    pub fn splice(self, start: i32, delete: i32, insert: &[Key]) -> Key {
        let old_size = self.size();
        self.mark_dirty();
        let mut after = self.child_at(start + delete);
        let mut before = match start {
            0 => None,
            start if start == old_size => self.last_child(),
            start => self.child_at(start).and_then(Key::prev),
        };
        let first = before.map_or_else(|| self.first_child(), Key::next);
        let gone: Vec<Key> = std::iter::successors(first, |key| key.next()).take(delete.max(0) as usize).collect();
        if !gone.is_empty() {
            gone.iter().for_each(|key| key.mark_dirty());
            Key::link(self, before, after);
            self.write_element(|body| body.size -= gone.len() as i32);
            for key in &gone {
                key.write(|node| (node.parent, node.prev, node.next) = (None, None, None));
            }
        }
        let mut last = before;
        for node in insert {
            if last == Some(*node) {
                before = node.prev();
                last = before;
            }
            if after == Some(*node) {
                after = node.next();
            }
            node.detach();
            node.insert_between(self, last, after);
            self.write_element(|body| body.size += 1);
            last = Some(*node);
        }
        if let Some(selection) = update::selection().filter(|_| !gone.is_empty()) {
            for point in selection.points() {
                let is_gone = |key: &Key| gone.contains(key) && !insert.contains(key);
                let key = point.key();
                if is_gone(&key) || key.parents().iter().any(is_gone) {
                    point.move_to_sibling(key, self, before, after);
                }
            }
            if self.size() == 0 && !self.can_be_empty() && !self.is_root() {
                self.remove(false);
            }
        }
        self
    }
}

/// Moving the selection to a node.
impl Key {
    /// Without places: to the end.
    pub fn select(self, anchor: Option<i32>, focus: Option<i32>) -> RangeSel {
        if self.is_text() {
            return self.select_text(anchor, focus);
        }
        let size = self.size();
        if !self.can_be_empty() {
            let at_end = |offset: Option<i32>| offset.is_none_or(|offset| offset == size);
            let child = if (anchor, focus) == (Some(0), Some(0)) {
                self.first_child().map(|child| (child, Some(0)))
            } else if at_end(anchor) && at_end(focus) {
                self.last_child().map(|child| (child, None))
            } else {
                None
            };
            if let Some((child, offset)) = child.filter(|(child, _)| child.is_text() || child.is_element()) {
                return child.select(offset, offset);
            }
        }
        let (anchor, focus) = (anchor.unwrap_or(size), focus.unwrap_or(size));
        match update::selection() {
            Some(selection) => {
                selection.anchor.set(self, anchor, PointKind::Element);
                selection.focus.set(self, focus, PointKind::Element);
                selection.set_dirty(true);
                selection
            }
            None => RangeSel::make(self, anchor, self, focus, PointKind::Element),
        }
    }
    fn select_text(self, anchor: Option<i32>, focus: Option<i32>) -> RangeSel {
        let size = self.text_content().len();
        let (anchor, focus) = (anchor.unwrap_or(size), focus.unwrap_or(size));
        match update::selection() {
            Some(selection) => {
                let composing = update::composition_key();
                if composing.is_some_and(|key| key == selection.anchor.key() || key == selection.focus.key()) {
                    update::set_composition_key(Some(self));
                }
                selection.set_text_range(self, anchor, self, focus);
                selection
            }
            None => RangeSel::make(self, anchor, self, focus, PointKind::Text),
        }
    }
    pub fn select_start(self) -> RangeSel {
        if self.is_text() {
            return self.select(Some(0), Some(0));
        }
        if self.is_element() {
            return match self.first_descendant() {
                Some(first) => first.select_start(),
                None => self.select(None, None),
            };
        }
        self.select_previous(None, None)
    }
    pub fn select_end(self) -> RangeSel {
        if self.is_text() {
            let size = Some(self.text_size());
            return self.select(size, size);
        }
        if self.is_element() {
            return match self.last_descendant() {
                Some(last) => last.select_end(),
                None => self.select(None, None),
            };
        }
        self.select_next(Some(0), Some(0))
    }
    pub fn select_previous(self, anchor: Option<i32>, focus: Option<i32>) -> RangeSel {
        self.select_adjacent(Dir::Previous, anchor, focus)
    }
    pub fn select_next(self, anchor: Option<i32>, focus: Option<i32>) -> RangeSel {
        self.select_adjacent(Dir::Next, anchor, focus)
    }
    fn select_adjacent(self, dir: Dir, anchor: Option<i32>, focus: Option<i32>) -> RangeSel {
        let is_next = dir == Dir::Next;
        let parent = self.parent().unwrap_or(ROOT);
        let start = |here: bool| if here { Some(0) } else { None };
        match self.sibling(dir) {
            None => parent.select(start(!is_next), start(!is_next)),
            Some(sibling) if sibling.is_element() => sibling.select(start(is_next), start(is_next)),
            Some(sibling) if sibling.is_text() => sibling.select(anchor, focus),
            Some(sibling) => {
                let index = Some(sibling.index() + !is_next as i32);
                parent.select(index, index)
            }
        }
    }
    pub(super) fn mode(self) -> Mode {
        self.read(|node| node.text().map(|body| body.mode).unwrap_or_default())
    }
}
