// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalReconciler.ts and LexicalDOMSlot.ts

//! Brings the page from one state of the field to the next.

use super::dom;
use super::editor::{Dirt, DirtyElements, Editor, KeySet};
use super::node::{Body, Key, NodeData, Shape, ROOT};
use super::state::State;
use super::theme::element;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::rc::Rc;
use web_sys::{HtmlElement, Node};

const MANAGED: &str = "data-lexical-managed-linebreak";

struct Work<'a> {
    prev: &'a State,
    next: &'a State,
    editor: &'a Editor,
    all: bool,
    elements: DirtyElements,
    leaves: KeySet,
    /// The elements of nodes that got a new one on the way.
    old: RefCell<FxHashMap<Key, HtmlElement>>,
}

pub fn reconcile_root(prev: &State, next: &State, editor: &Editor) {
    let work = Work {
        prev,
        next,
        editor,
        all: editor.0.dirt.get() == Dirt::Full,
        elements: editor.0.dirty_elements.borrow().clone(),
        leaves: editor.0.dirty_leaves.borrow().clone(),
        old: RefCell::default(),
    };
    work.reconcile(ROOT, None);
}

pub(super) fn children(state: &State, node: &NodeData) -> Vec<Key> {
    let first = node.element().and_then(|element| element.first);
    std::iter::successors(first, |key| state.node(*key)?.next).collect()
}

/// Puts `child` in front of `before`, or where the children end.
fn insert(parent: &HtmlElement, child: &Node, before: Option<&Node>) {
    let line_break = dom::managed_break(parent);
    let _ = parent.insert_before(child, before.or(line_break.as_ref().map(AsRef::as_ref)));
}

pub(super) fn put_managed_break(parent: &HtmlElement) {
    let present = dom::managed_break(parent);
    if let Some(present) = &present {
        let first = parent.query_selector(":scope > br[data-lexical-managed-linebreak]").ok().flatten();
        if first.as_ref() == Some(present) {
            return;
        }
        present.remove();
    }
    let line_break = element("br");
    let _ = line_break.set_attribute(MANAGED, "true");
    let _ = parent.append_child(&line_break);
    dom::set_managed_break(parent, Some(&line_break));
}

/// An element that ends in nothing the caret can stand on gets a `<br>`.
fn update_managed_break(state: &State, node: &NodeData, parent: &HtmlElement) {
    let last = node.element().and_then(|element| element.last).and_then(|last| state.node(last));
    let needed = last.is_none_or(|last| match last.class.shape() {
        Shape::LineBreak => true,
        Shape::Decorator => last.class.is_inline(),
        _ => false,
    });
    match dom::managed_break(parent) {
        None if needed => put_managed_break(parent),
        Some(present) if !needed => {
            present.remove();
            dom::set_managed_break(parent, None);
        }
        _ => {}
    }
}

fn set_direction(dom: &HtmlElement, node: &NodeData) {
    if node.parent == Some(ROOT) {
        dom.set_dir("auto");
    } else {
        let _ = dom.remove_attribute("dir");
    }
}

impl Work<'_> {
    fn is_dirty(&self, key: Key) -> bool {
        self.all || self.leaves.contains(&key) || self.elements.contains_key(&key)
    }
    fn old_dom(&self, key: Key) -> Option<HtmlElement> {
        self.old.borrow().get(&key).cloned().or_else(|| self.editor.element_of(key))
    }

    fn destroy(&self, key: Key, parent: Option<&HtmlElement>) {
        if let (Some(parent), Some(dom)) = (parent, self.old_dom(key)) {
            if dom.parent_node().as_ref() == Some(parent.as_ref()) {
                let _ = parent.remove_child(&dom);
            }
        }
        if self.next.has(key) {
            return;
        }
        self.editor.0.dom.borrow_mut().remove(&key);
        if let Some(node) = self.prev.node(key) {
            self.destroy_all(&children(self.prev, &node), None);
        }
    }
    fn destroy_all(&self, keys: &[Key], parent: Option<&HtmlElement>) {
        keys.iter().for_each(|key| self.destroy(*key, parent));
    }

    /// With a place, puts it there; an element from another parent is moved.
    fn create(&self, key: Key, place: Option<(&HtmlElement, Option<Node>)>) -> Option<HtmlElement> {
        let node = self.next.node(key)?;
        let prev = self.prev.node(key);
        if let (Some((parent, before)), Some(prev)) = (&place, &prev) {
            if let Some(dom) = self.old_dom(key).filter(|_| prev.parent != node.parent) {
                insert(parent, &dom, before.as_ref());
                return self.reconcile(key, Some(parent));
            }
        }
        let dom = node.class.create_dom(&node);
        dom::set_key(&dom, self.editor.id(), key.0);
        if let Some(old) = self.editor.0.dom.borrow_mut().insert(key, dom.clone()) {
            self.old.borrow_mut().entry(key).or_insert(old);
        }
        let place = place.map(|(parent, before)| {
            let ahead = before.as_ref().and_then(|before| before.previous_sibling());
            (parent, before, ahead)
        });
        match &node.body {
            Body::Text(_) => {
                let _ = dom.set_attribute("data-lexical-text", "true");
            }
            Body::Element(_) => {
                set_direction(&dom, &node);
                self.create_all(&children(self.next, &node), &dom, None);
                if !node.class.is_inline() {
                    update_managed_break(self.next, &node, &dom);
                }
            }
            Body::Leaf if node.class.shape() == Shape::Decorator => {
                let _ = dom.set_attribute("data-lexical-decorator", "true");
                dom::set_unmanaged(&dom);
                self.decorate(&node);
                dom.set_content_editable("false");
            }
            Body::Leaf => {}
        }
        if let Some(prev) = prev {
            self.destroy_all(&children(self.prev, &prev), None);
        }
        if let Some((parent, before, ahead)) = place {
            let is_in = |node: &Node| node.parent_node().as_ref() == Some(parent.as_ref());
            // What it was to stand before may have moved into it.
            let moved = before.as_ref().is_some_and(|before| !is_in(before)) && ahead.as_ref().is_none_or(is_in);
            let before = match (moved, ahead) {
                (true, Some(ahead)) => ahead.next_sibling(),
                (true, None) => parent.first_child(),
                (false, _) => before,
            };
            insert(parent, &dom, before.as_ref());
        }
        Some(dom)
    }
    fn create_all(&self, keys: &[Key], parent: &HtmlElement, before: Option<Node>) {
        for key in keys {
            self.create(*key, Some((parent, before.clone())));
        }
    }

    fn decorate(&self, node: &NodeData) {
        let mut pending = self.editor.0.pending_decorators.borrow_mut();
        if pending.is_none() {
            let current = self.editor.0.decorators.borrow();
            if current.get(&node.key).is_some_and(|class| Rc::ptr_eq(class, &node.class)) {
                return;
            }
            *pending = Some(current.clone());
        }
        if let Some(pending) = pending.as_mut() {
            pending.insert(node.key, node.class.clone());
        }
    }

    fn reconcile(&self, key: Key, parent: Option<&HtmlElement>) -> Option<HtmlElement> {
        let (prev, next) = (self.prev.node(key)?, self.next.node(key)?);
        let is_dirty = self.is_dirty(key);
        let dom = if key == ROOT { self.editor.root_element()? } else { self.editor.element_of(key)? };
        if !is_dirty && Rc::ptr_eq(&prev, &next) {
            return Some(dom);
        }
        if next.class.update_dom(&next, &prev, &dom) {
            let new = self.create(key, None)?;
            if let Some(parent) = parent {
                let _ = parent.replace_child(&new, &dom);
            }
            self.destroy(key, None);
            return Some(new);
        }
        match &next.body {
            Body::Element(_) => {
                if is_dirty {
                    self.reconcile_children(&prev, &next, &dom);
                    if key != ROOT {
                        self.take_first_format(key);
                        if !next.class.is_inline() {
                            update_managed_break(self.next, &next, &dom);
                        }
                    }
                }
                if key != ROOT && (self.all || next.parent != prev.parent) {
                    set_direction(&dom, &next);
                }
            }
            Body::Leaf if next.class.shape() == Shape::Decorator => self.decorate(&next),
            _ => {}
        }
        Some(dom)
    }

    /// An element remembers how its first text looks, for when it is emptied.
    fn take_first_format(&self, key: Key) {
        if let Some(text) = key.all_texts().first() {
            if text.format() != key.text_format() {
                key.set_text_format(text.format());
            }
            if text.style() != key.text_style() {
                key.set_text_style(text.style());
            }
        }
    }

    fn reconcile_children(&self, prev: &NodeData, next: &NodeData, dom: &HtmlElement) {
        let (before, after) = (children(self.prev, prev), children(self.next, next));
        match (before.as_slice(), after.as_slice()) {
            ([old], [new]) if old == new => {
                self.reconcile(*new, Some(dom));
            }
            ([old], [new]) => {
                let last = self.old_dom(*old);
                let Some(made) = self.create(*new, None) else { return };
                match last.filter(|last| last.parent_node().as_ref() == Some(dom.as_ref())) {
                    Some(last) => {
                        let _ = dom.replace_child(&made, &last);
                    }
                    None => insert(dom, &made, None),
                }
                self.destroy(*old, None);
            }
            ([], new) => self.create_all(new, dom, None),
            (old, []) => {
                let at_once = dom::managed_break(dom).is_none();
                self.destroy_all(old, (!at_once).then_some(dom));
                if at_once {
                    dom.set_text_content(Some(""));
                }
            }
            (old, new) => self.reconcile_lists(old, new, dom),
        }
    }

    fn reconcile_lists(&self, old: &[Key], new: &[Key], dom: &HtmlElement) {
        let is_in = |node: &Node| node.parent_node().as_ref() == Some(dom.as_ref());
        let mut sets: Option<(FxHashSet<Key>, FxHashSet<Key>)> = None;
        let line_break = dom::managed_break(dom);
        let mut at = dom.first_child().filter(|first| line_break.as_ref().is_none_or(|it| first != it.as_ref()));
        let (mut i, mut j) = (0, 0);
        while let (Some(&from), Some(&to)) = (old.get(i), new.get(j)) {
            if from == to {
                at = self.reconcile(to, Some(dom)).and_then(|dom| dom.next_sibling());
                i += 1;
                j += 1;
                continue;
            }
            let is_fresh = sets.is_none();
            let (left, coming) =
                sets.get_or_insert_with(|| (old[i..].iter().copied().collect(), new[j..].iter().copied().collect()));
            if !is_fresh && !left.contains(&from) {
                i += 1;
                continue;
            }
            if !coming.contains(&from) {
                if let Some(gone) = self.old_dom(from).filter(|gone| is_in(gone)) {
                    at = gone.next_sibling();
                }
                self.destroy(from, Some(dom));
                i += 1;
                left.remove(&from);
                continue;
            }
            if !left.contains(&to) {
                let made = self.create(to, Some((dom, at.clone())));
                if at.as_ref().is_some_and(|at| !is_in(at)) {
                    at = made.and_then(|made| made.next_sibling());
                }
                j += 1;
            } else {
                if let Some(child) = self.editor.element_of(to) {
                    if at.as_ref() != Some(child.as_ref()) {
                        insert(dom, &child, at.as_ref());
                    }
                }
                at = self.reconcile(to, Some(dom)).and_then(|dom| dom.next_sibling());
                i += 1;
                j += 1;
            }
        }
        if i >= old.len() {
            self.create_all(&new[j.min(new.len())..], dom, None);
        } else {
            self.destroy_all(&old[i..], Some(dom));
        }
    }
}
