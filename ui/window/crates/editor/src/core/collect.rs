// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalGC.ts

//! Forgets nodes that no longer hang in the field.

use super::editor::Editor;
use super::node::Key;
use super::state::State;

pub fn decorators(editor: &Editor, next: &State) {
    let current = editor.0.pending_decorators.borrow().clone().unwrap_or_else(|| editor.decorators());
    if current.keys().any(|key| !next.has(*key)) {
        let kept = current.into_iter().filter(|(key, _)| next.has(*key)).collect();
        *editor.0.pending_decorators.borrow_mut() = Some(kept);
    }
}

pub fn nodes(editor: &Editor, previous: &State, next: &State) {
    let mut gone = Vec::new();
    let mut elements = editor.0.dirty_elements.borrow_mut();
    let mut leaves = editor.0.dirty_leaves.borrow_mut();
    let dirty: Vec<Key> = elements.keys().copied().collect();
    for key in dirty {
        if next.has(key) && !key.is_attached() {
            for child in key.children().into_iter().filter(|child| child.parent() == Some(key)) {
                inside(child, &|key| elements.contains_key(&key), &mut gone);
            }
            gone.push(key);
        }
    }
    gone.extend(leaves.iter().copied().filter(|key| next.has(*key) && !key.is_attached()));
    let mut nodes = next.0.nodes.borrow_mut();
    for key in gone {
        if !previous.has(key) {
            elements.shift_remove(&key);
            leaves.shift_remove(&key);
        }
        nodes.swap_remove(&key);
    }
    drop(nodes);
    let composing = editor.0.composition_key.get();
    if composing.is_some_and(|key| !next.has(key)) {
        editor.0.composition_key.set(None);
    }
}

fn inside(key: Key, is_dirty: &dyn Fn(Key) -> bool, gone: &mut Vec<Key>) {
    if key.is_element() {
        if is_dirty(key) {
            return;
        }
        for child in key.children().into_iter().filter(|child| child.parent() == Some(key)) {
            inside(child, is_dirty, gone);
        }
    }
    gone.push(key);
}
