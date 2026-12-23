// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/caret/LexicalCaretUtils.ts

//! Taking out what a range covers.

use super::caret::{common_ancestor, At, Caret, CaretRange, Common};
use super::node::{Key, Mode, ROOT};
use super::tree::Dir;
use rustc_hash::FxHashSet;

fn candidates(anchor: Caret) -> Vec<Caret> {
    let first = if anchor.is_child() { anchor.parent_caret() } else { Some(anchor.as_sibling()) };
    let outwards = std::iter::successors(first, |caret| caret.parent_caret());
    std::iter::once(anchor).chain(outwards.map(Caret::rewound)).collect()
}

fn first_attached<'a>(candidates: impl IntoIterator<Item = &'a Caret>) -> Option<Caret> {
    candidates.into_iter().find(|caret| caret.origin.is_attached()).map(|caret| caret.normalized())
}

/// `$removeTextFromCaretRange`; returns the place that is left.
pub fn remove_text(initial: CaretRange) -> CaretRange {
    if initial.is_collapsed() {
        return initial;
    }
    let range = initial.towards(Dir::Next);
    let container = std::iter::successors(Some(range.anchor.origin), |key| key.parent()).find(|key| key.is_root());
    let mut anchors = candidates(range.anchor);
    let mut focuses = candidates(range.focus.flipped());
    let mut seen: FxHashSet<Key> = FxHashSet::default();
    let mut removed = Vec::new();
    for caret in range.carets() {
        if caret.is_child() {
            seen.insert(caret.origin);
        } else if caret.is_sibling() && (!caret.origin.is_element() || seen.contains(&caret.origin)) {
            removed.push(caret.origin);
        }
    }
    let mut parents: Vec<Key> = Vec::new();
    for node in removed {
        if let Some(parent) = node.parent().filter(|parent| !seen.contains(parent) && !parents.contains(parent)) {
            parents.push(parent);
        }
        node.detach();
    }
    for parent in parents {
        if !parent.can_be_empty() && !parent.is_root() && parent.is_empty() && parent.is_attached() {
            parent.remove(false);
        }
    }
    for slice in range.text_slices().into_iter().flatten() {
        let origin = slice.caret.origin;
        let before = Caret::sibling(origin, Dir::Next).rewound();
        let mode = origin.mode();
        if slice.distance.abs() == origin.text_size() || (mode == Mode::Token && slice.distance != 0) {
            if let Some(node) = before.node() {
                node.remove(false);
            }
        } else if slice.distance != 0 {
            let (start, end) = slice.ends();
            let text = origin.text_content().splice(start, end - start, &Default::default());
            let mut next = Caret::text(origin.set_text(text), Dir::Next, start);
            if mode == Mode::Segmented {
                let plain = Key::text(origin.text_content()).set_style(origin.style()).set_format(origin.format());
                plain.set_unmergeable(origin.is_unmergeable());
                origin.replace(plain, false);
                next = Caret::text(plain, Dir::Next, start);
            }
            if anchors[0].origin == origin {
                anchors[0] = next;
            }
            if focuses[0].origin == origin {
                focuses[0] = next.flipped();
            }
        }
    }
    let anchor = first_attached(&anchors);
    let focus = first_attached(&focuses);
    if let Some((anchor_block, focus_block)) = blocks_to_merge(anchor, focus, &seen) {
        anchor_block.append(&focus_block.children());
        let mut parent = focus_block.parent();
        focus_block.remove(true);
        while let Some(element) = parent.filter(|parent| parent.is_empty()) {
            parent = element.parent();
            element.remove(true);
        }
    } else if let Some(focus) = focus {
        remove_empty_block(focus, &seen);
    }
    if let Some(container) = container {
        refill(container);
    }
    let left = first_attached(anchor.iter().chain(&focus).chain(&anchors).chain(&focuses));
    let left = left.unwrap_or(Caret { origin: ROOT, at: At::Child, dir: Dir::Next }).towards(initial.dir());
    CaretRange::new(left, left)
}

fn remove_empty_block(focus: Caret, seen: &FxHashSet<Key>) {
    let block = focus.parent().filter(|block| block.is_block());
    let parent = block.and_then(Key::parent).filter(|parent| !parent.is_root());
    let Some((block, mut parent)) = block.zip(parent).map(|(block, parent)| (block, Some(parent))) else { return };
    if !block.is_empty() || !seen.contains(&block) {
        return;
    }
    block.remove(true);
    while let Some(element) = parent.filter(|parent| !parent.is_root() && parent.is_empty()) {
        let above = element.parent();
        if above.is_some_and(|above| above.is_root() && above.size() <= 1) && element.can_be_empty() {
            break;
        }
        parent = above;
        element.remove(true);
    }
}

/// `$restoreEmptyContainerParagraph`: the root never stays empty.
pub fn refill(container: Key) -> Option<Key> {
    if !container.is_root() || container.size() != 0 {
        return None;
    }
    let paragraph = Key::paragraph();
    container.append(&[paragraph]);
    Some(paragraph)
}

fn blocks_to_merge(anchor: Option<Caret>, focus: Option<Caret>, seen: &FxHashSet<Key>) -> Option<(Key, Key)> {
    let (anchor, focus) = (anchor?.parent()?, focus?.parent()?);
    let Common::Branch(common, ..) = common_ancestor(anchor, focus) else { return None };
    let outermost = |start: Key, only_seen: bool| {
        let mut block = None;
        for node in std::iter::successors(Some(start), |key| key.parent()).take_while(|key| *key != common) {
            if node.is_root() {
                return None;
            }
            if (!only_seen || seen.contains(&node)) && node.is_block() {
                block = Some(node);
            }
        }
        block
    };
    Some((outermost(anchor, false)?, outermost(focus, true)?))
}

/// `$isBlockFullySelected`.
pub fn covers(range: CaretRange, block: Key) -> bool {
    let range = range.towards(Dir::Next);
    let inside = |dir| Caret { origin: block, at: At::Child, dir }.normalized().towards(Dir::Next);
    range.anchor.order(inside(Dir::Next)).is_le() && range.focus.order(inside(Dir::Previous)).is_ge()
}

/// `$getNodesFromCaretRangeCompat`.
pub fn nodes(range: CaretRange) -> Vec<Key> {
    let range = range.towards(Dir::Next);
    let mut nodes = Vec::new();
    let [before, after] = range.text_slices();
    nodes.extend(before.map(|slice| slice.caret.origin));
    let mut seen: FxHashSet<Key> = FxHashSet::default();
    let mut open = 0;
    for caret in range.carets() {
        if caret.is_child() {
            if nodes.is_empty() {
                seen.insert(caret.origin);
            } else {
                open += 1;
                nodes.push(caret.origin);
            }
        } else if !caret.origin.is_element() || open == 0 {
            nodes.push(caret.origin);
        } else {
            open -= 1;
        }
    }
    nodes.extend(after.map(|slice| slice.caret.origin));
    if range.focus.is_sibling() && range.focus.origin.is_element() && range.focus.node().is_none() {
        let mut caret = Caret::child(range.focus.origin, Dir::Previous);
        while let Some(at) = caret.filter(|caret| {
            let origin = caret.origin;
            caret.is_child() && seen.contains(&origin) && !origin.is_empty() && nodes.last() == Some(&origin)
        }) {
            seen.remove(&at.origin);
            nodes.pop();
            caret = at.adjacent_child();
        }
    }
    while let Some(last) = nodes.last().filter(|_| nodes.len() > 1) {
        if !last.is_element() || open > 0 || last.is_empty() || seen.contains(last) {
            break;
        }
        nodes.pop();
    }
    if nodes.is_empty() && range.is_collapsed() {
        let (caret, flipped) = (range.anchor.normalized(), range.anchor.flipped().normalized());
        let candidate = |caret: Caret| match caret.at {
            At::Text(_) => Some(caret.origin),
            _ => caret.node(),
        };
        let own = if range.anchor.node().is_some() { caret.origin } else { flipped.origin };
        nodes.push(candidate(caret).or_else(|| candidate(flipped)).unwrap_or(own));
    }
    nodes
}
