// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/history 0.54.0 src/index.ts

//! Undo and redo.

use super::commands::*;
use super::editor::{Editor, KeySet, Updated};
use super::node::{Key, NodeData, ROOT};
use super::selection::{PointKind, RangeSel};
use super::state::State;
use super::update::tag;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum Merge {
    Merge,
    Push,
    Discard,
}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Other,
    Composing,
    InsertAfter,
    DeleteBefore,
    DeleteAfter,
}

#[derive(Default)]
struct History {
    current: RefCell<Option<State>>,
    undo: RefCell<Vec<State>>,
    redo: RefCell<Vec<State>>,
    max_depth: usize,
}

fn change_type(update: &Updated, prev: &State, composing: bool) -> Change {
    if composing {
        return Change::Composing;
    }
    let next = &update.state;
    let collapsed = |state: &State| state.selection().filter(RangeSel::is_collapsed);
    let Some((now, before)) = collapsed(next).zip(collapsed(prev)) else { return Change::Other };
    let leaves = update.dirty_leaves.iter().copied();
    let elements = update.dirty_elements.iter().filter(|(key, own)| **own && **key != ROOT).map(|(key, _)| *key);
    let dirty: Vec<Rc<NodeData>> = leaves.chain(elements).filter_map(|key| next.node(key)).collect();
    let (now, before) = (&now.anchor, &before.anchor);
    let node = match dirty.as_slice() {
        [] => return Change::Other,
        [node] => node,
        _ => {
            let fresh = next.node(now.key()).filter(|_| next.has(before.key()) && !prev.has(now.key()));
            let is_letter = fresh.is_some_and(|node| node.text().is_some_and(|body| body.text.len() == 1));
            return if is_letter && now.offset() == 1 { Change::InsertAfter } else { Change::Other };
        }
    };
    let prev_node = prev.node(node.key);
    let Some((new, old)) = node.text().zip(prev_node.as_ref().and_then(|node| node.text())) else {
        return Change::Other;
    };
    if new.mode != old.mode || new.text == old.text || now.key() != before.key() || now.kind() != PointKind::Text {
        return Change::Other;
    }
    match (new.text.len() - old.text.len(), now.offset() - before.offset()) {
        (1, 1) => Change::InsertAfter,
        (-1, -1) => Change::DeleteBefore,
        (-1, 0) => Change::DeleteAfter,
        _ => Change::Other,
    }
}

/// The nodes would be saved the same way.
fn reads_the_same(a: &NodeData, b: &NodeData) -> bool {
    let same_class = Rc::ptr_eq(&a.class, &b.class) || format!("{:?}", a.class) == format!("{:?}", b.class);
    same_class
        && match (a.text(), b.text()) {
            (Some(a), Some(b)) => {
                a.text == b.text
                    && a.format == b.format
                    && a.style == b.style
                    && a.mode == b.mode
                    && a.unmergeable == b.unmergeable
            }
            (None, None) => a.element().zip(b.element()).is_none_or(|(a, b)| {
                a.text_format == b.text_format && a.text_style == b.text_style && a.size == b.size
            }),
            _ => false,
        }
}
fn children(state: &State, node: &NodeData) -> Vec<Key> {
    let first = node.element().and_then(|element| element.first);
    std::iter::successors(first, |key| state.node(*key)?.next).collect()
}
fn all_unchanged(keys: &KeySet, prev: &State, next: &State) -> bool {
    keys.iter().all(|key| match (prev.node(*key), next.node(*key)) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            Rc::ptr_eq(&a, &b) || (reads_the_same(&a, &b) && children(prev, &a) == children(next, &b))
        }
        _ => false,
    })
}
fn text_unchanged(key: Key, prev: &State, next: &State) -> bool {
    let kinds = |state: &State, kind| {
        state.selection().is_some_and(|it| it.anchor.kind() == kind && it.focus.kind() == kind)
    };
    let deletes_line = kinds(prev, PointKind::Element) && kinds(next, PointKind::Text);
    let Some((a, b)) = prev.node(key).zip(next.node(key)) else { return false };
    !deletes_line && a.text().is_some() && b.text().is_some() && a.parent == b.parent && reads_the_same(&a, &b)
}

/// Before an input method began: when, what kind of change, and the state.
struct Composition {
    time: f64,
    change: Change,
    state: State,
    dirty: KeySet,
}

/// Whether a change begins a new step or belongs to the last one.
struct Judge {
    time: Cell<f64>,
    change: Cell<Change>,
    composition: RefCell<Option<Composition>>,
    delay: f64,
}

impl Judge {
    fn judge(&self, editor: &Editor, update: &Updated) -> Merge {
        let now = js_sys::Date::now();
        let has = |tag: &str| update.tags.contains(tag);
        if has(tag::COMPOSITION_START) {
            *self.composition.borrow_mut() = Some(Composition {
                time: self.time.get(),
                change: self.change.get(),
                state: update.previous.clone(),
                dirty: KeySet::default(),
            });
        }
        if let Some(composition) = &mut *self.composition.borrow_mut() {
            composition.dirty.extend(&update.dirty_leaves);
            composition.dirty.extend(update.dirty_elements.keys());
        }
        if has(tag::HISTORIC) {
            self.change.set(Change::Other);
            self.time.set(now);
            self.composition.take();
            return Merge::Discard;
        }
        let ended = if has(tag::COMPOSITION_END) { self.composition.take() } else { None };
        let mut prev = &update.previous;
        if let Some(composition) = &ended {
            self.time.set(composition.time);
            self.change.set(composition.change);
            prev = &composition.state;
        }
        let composing = editor.is_composing();
        let is_dirty = !update.dirty_leaves.is_empty() || !update.dirty_elements.is_empty();
        let change = if has(tag::PASTE) || has(tag::CUT) || (!is_dirty && !composing) {
            Change::Other
        } else {
            change_type(update, prev, composing)
        };
        let pushes = has(tag::HISTORY_PUSH);
        if let Some(composition) = ended.as_ref().filter(|_| !pushes) {
            if all_unchanged(&composition.dirty, &composition.state, &update.state) {
                return Merge::Merge;
            }
        }
        let recent = change != Change::Other && change == self.change.get() && now < self.time.get() + self.delay;
        let result = if !pushes && has(tag::HISTORY_MERGE) {
            Merge::Merge
        } else if change == Change::Composing {
            Merge::Discard
        } else if !is_dirty {
            if update.state.selection().is_some() {
                Merge::Merge
            } else {
                Merge::Discard
            }
        } else if !pushes && recent {
            Merge::Merge
        } else {
            let only = update.dirty_leaves.first().filter(|_| !pushes && update.dirty_leaves.len() == 1);
            match only.is_some_and(|key| text_unchanged(*key, prev, &update.state)) {
                true => Merge::Merge,
                false => Merge::Push,
            }
        };
        self.time.set(now);
        self.change.set(change);
        result
    }
}

impl History {
    fn note(&self, editor: &Editor, judge: &Judge, update: &Updated) {
        if self.current.borrow().as_ref() == Some(&update.state) {
            return;
        }
        match judge.judge(editor, update) {
            Merge::Discard => return,
            Merge::Merge => {}
            Merge::Push => {
                if !self.redo.take().is_empty() {
                    editor.dispatch(CAN_REDO, false);
                }
                let current = self.current.borrow().clone();
                if let Some(current) = current {
                    let mut undo = self.undo.borrow_mut();
                    undo.push(current);
                    let extra = undo.len().saturating_sub(self.max_depth);
                    undo.drain(..extra);
                    drop(undo);
                    editor.dispatch(CAN_UNDO, true);
                }
            }
        }
        *self.current.borrow_mut() = Some(update.state.clone());
    }

    fn step(&self, editor: &Editor, back: bool) {
        let (from, to) = if back { (&self.undo, &self.redo) } else { (&self.redo, &self.undo) };
        let (can_from, can_to) = if back { (CAN_UNDO, CAN_REDO) } else { (CAN_REDO, CAN_UNDO) };
        let Some(entry) = from.borrow_mut().pop() else { return };
        let current = self.current.borrow().clone().or_else(|| Some(editor.state()).filter(|state| !state.is_empty()));
        if let Some(current) = current {
            to.borrow_mut().push(current);
            editor.dispatch(can_to, true);
        }
        if from.borrow().is_empty() {
            editor.dispatch(can_from, false);
        }
        *self.current.borrow_mut() = Some(entry.clone());
        editor.set_state(&entry, Some(tag::HISTORIC));
    }

    fn clear(&self) {
        self.undo.take();
        self.redo.take();
        self.current.take();
    }
}

/// Changes of the same kind within `delay` milliseconds are one step.
pub fn register(editor: &Editor, delay: f64) -> Off {
    register_with_depth(editor, delay, usize::MAX)
}

/// Keeps no more than `max_depth` steps.
pub fn register_with_depth(editor: &Editor, delay: f64, max_depth: usize) -> Off {
    let history = Rc::new(History { max_depth, ..History::default() });
    let judge = Judge {
        time: Cell::new(js_sys::Date::now()),
        change: Cell::new(Change::Other),
        composition: RefCell::default(),
        delay,
    };
    let step = |back: bool| {
        let (history, weak) = (history.clone(), editor.downgrade());
        move |_: &()| {
            if let Some(editor) = weak.upgrade() {
                history.step(&editor, back);
            }
            true
        }
    };
    let weak = editor.downgrade();
    let (on_clear, on_reset, on_update) = (history.clone(), history.clone(), history.clone());
    let weak_update = editor.downgrade();
    off_all([
        editor.on_command(UNDO, Priority::Editor, step(true)),
        editor.on_command(REDO, Priority::Editor, step(false)),
        editor.on_command(CLEAR_EDITOR, Priority::Editor, move |_| {
            on_clear.clear();
            false
        }),
        editor.on_command(CLEAR_HISTORY, Priority::Editor, move |_| {
            on_reset.clear();
            if let Some(editor) = weak.upgrade() {
                editor.dispatch(CAN_REDO, false);
                editor.dispatch(CAN_UNDO, false);
            }
            true
        }),
        editor.on_update(move |update| {
            if let Some(editor) = weak_update.upgrade() {
                on_update.note(&editor, &judge, update);
            }
        }),
    ])
}
