// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalNormalization.ts, and $normalizeShadowRootChildren of LexicalElementNode.ts

use super::editor::Editor;
use super::node::Key;
use super::selection::{Point, PointKind, RangeSel};
use super::update::{self, tag, Active};

fn can_merge(a: Key, b: Key) -> bool {
    let (Some(a), Some(b)) = (a.get(), b.get()) else { return false };
    match (a.text(), b.text()) {
        (Some(a), Some(b)) => a.mode == b.mode && a.format == b.format && a.style == b.style,
        _ => false,
    }
}

fn merge(a: Key, b: Key) -> Key {
    a.merge_with_sibling(b);
    if let Some(editor) = Active::editor() {
        editor.0.normalized.borrow_mut().extend([a, b]);
    }
    a
}

fn is_plain(key: Key) -> bool {
    key.is_text() && key.is_simple_text() && !key.is_unmergeable()
}

/// Takes empty texts away and joins texts that look the same.
pub fn text(start: Key) {
    let mut node = start;
    if node.raw_text().is_empty() && is_plain(node) {
        node.remove(false);
        return;
    }
    let Some(editor) = Active::editor() else { return };
    let composing = editor.0.composition_key.get();
    let held = composing.is_some()
        && (editor.0.composition_merge_held.get() == composing || update::has_tag(tag::DEFER_COMPOSITION_MERGE));
    let holds = |a: Key, b: Key| {
        let holds = held && (Some(a) == composing || Some(b) == composing) && can_merge(a, b);
        if holds {
            editor.0.composition_merge_held.set(composing);
        }
        holds
    };
    while let Some(prev) = node.prev().filter(|prev| is_plain(*prev)) {
        if prev.raw_text().is_empty() {
            prev.remove(false);
            continue;
        }
        if !holds(prev, node) && can_merge(prev, node) {
            node = merge(prev, node);
        }
        break;
    }
    while let Some(next) = node.next().filter(|next| is_plain(*next)) {
        if next.raw_text().is_empty() {
            next.remove(false);
            continue;
        }
        if !holds(node, next) && can_merge(node, next) {
            merge(node, next);
        }
        break;
    }
}

/// `$normalizeAllDirtyTextNodes`.
pub fn all_dirty(editor: &Editor) {
    let leaves = editor.0.dirty_leaves.borrow().clone();
    for key in leaves {
        if is_plain(key) && key.is_attached() {
            text(key);
        }
    }
}

/// Nothing but paragraphs and the like stand in the root.
pub fn wrap_inline_children(root: Key) {
    let children = root.children();
    if !children.iter().any(|child| child.is_inline()) {
        return;
    }
    let points: Vec<(Point, Option<Key>, bool)> = update::selection()
        .into_iter()
        .flat_map(|selection| selection.points())
        .filter(|point| point.kind() == PointKind::Element && point.key() == root)
        .map(|point| {
            let child = children.get(point.offset() as usize).copied();
            let at_end = child.is_none();
            (point, child.or(children.last().copied()), at_end)
        })
        .collect();
    let mut block: Option<Key> = None;
    for child in children {
        if !child.is_inline() {
            block = None;
            continue;
        }
        let block = *block.get_or_insert_with(|| {
            let block = Key::paragraph();
            child.insert_before(block);
            block
        });
        block.append(&[child]);
    }
    for (point, child, at_end) in points {
        if let Some((child, parent)) = child.and_then(|child| Some((child, child.parent()?))) {
            point.set(parent, child.index() + at_end as i32, PointKind::Element);
        }
    }
}

pub fn selection(selection: &RangeSel) {
    selection.points().iter().for_each(point);
}

/// Goes into elements until a text or a leaf is reached.
fn point(point: &Point) {
    while point.kind() == PointKind::Element {
        let (node, offset) = (point.key(), point.offset());
        let at_end = offset == node.size();
        let Some(next) = node.child_at(if at_end { offset - 1 } else { offset }) else { break };
        if next.is_text() {
            point.set_if_changed(next, if at_end { next.text_size() } else { 0 }, PointKind::Text);
            break;
        }
        if !next.is_element() {
            break;
        }
        point.set_if_changed(next, if at_end { next.size() } else { 0 }, PointKind::Element);
    }
}
