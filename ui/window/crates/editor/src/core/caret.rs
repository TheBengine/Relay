// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/caret/LexicalCaret.ts

//! A place between nodes, with a way to look from it.

use super::node::{Key, ROOT};
use super::tree::Dir;
use rustc_hash::FxHashMap;
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    /// Inside the origin, before its first (or after its last) child.
    Child,
    /// Right after (or before) the origin.
    Sibling,
    /// In the origin's text.
    Text(i32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Caret {
    pub origin: Key,
    pub at: At,
    pub dir: Dir,
}

/// The far (`Next`) or near end of a text.
pub fn text_end(origin: Key, dir: Dir) -> i32 {
    match dir {
        Dir::Next => origin.text_size(),
        Dir::Previous => 0,
    }
}
pub fn clamp_offset(origin: Key, offset: i32) -> i32 {
    offset.clamp(0, origin.text_size())
}

impl Caret {
    pub fn child(origin: Key, dir: Dir) -> Option<Caret> {
        origin.is_element().then_some(Caret { origin, at: At::Child, dir })
    }
    pub fn sibling(origin: Key, dir: Dir) -> Caret {
        Caret { origin, at: At::Sibling, dir }
    }
    pub fn text(origin: Key, dir: Dir, offset: i32) -> Caret {
        Caret { origin, at: At::Text(clamp_offset(origin, offset)), dir }
    }
    pub fn is_child(self) -> bool {
        self.at == At::Child
    }
    pub fn is_sibling(self) -> bool {
        self.at == At::Sibling
    }
    pub fn text_offset(self) -> Option<i32> {
        match self.at {
            At::Text(offset) => Some(offset),
            _ => None,
        }
    }
    /// The node it looks at.
    pub fn node(self) -> Option<Key> {
        match (self.at, self.dir) {
            (At::Child, Dir::Next) => self.origin.first_child(),
            (At::Child, Dir::Previous) => self.origin.last_child(),
            (_, dir) => self.origin.sibling(dir),
        }
    }
    pub fn parent(self) -> Option<Key> {
        match self.at {
            At::Child => Some(self.origin),
            _ => self.origin.parent(),
        }
    }
    pub fn adjacent(self) -> Option<Caret> {
        self.node().map(|node| Caret::sibling(node, self.dir))
    }
    /// Into the origin, if it can be entered.
    fn inside_or_self(self) -> Caret {
        match self.at {
            At::Sibling => Caret::child(self.origin, self.dir).unwrap_or(self),
            _ => self,
        }
    }
    pub fn adjacent_child(self) -> Option<Caret> {
        self.adjacent().map(Caret::inside_or_self)
    }
    pub fn parent_caret(self) -> Option<Caret> {
        self.parent().filter(|parent| !parent.is_root()).map(|parent| Caret::sibling(parent, self.dir))
    }
    pub fn as_sibling(self) -> Caret {
        Caret::sibling(self.origin, self.dir)
    }
    /// The same place, looking the other way.
    pub fn flipped(self) -> Caret {
        let dir = self.dir.flip();
        if let At::Text(_) = self.at {
            return Caret { dir, ..self };
        }
        match self.node() {
            Some(node) => Caret::sibling(node, dir),
            None => Caret { origin: self.parent().unwrap_or(ROOT), at: At::Child, dir },
        }
    }
    pub fn towards(self, dir: Dir) -> Caret {
        if self.dir == dir {
            self
        } else {
            self.flipped()
        }
    }
    pub fn same_node(self, other: Caret) -> bool {
        self.dir == other.dir && self.origin == other.origin && self.is_child() == other.is_child()
    }
    /// Puts a node at the place.
    pub fn insert(self, node: Key) {
        match (self.at, self.dir) {
            (At::Child, Dir::Previous) => {
                self.origin.append(&[node]);
            }
            (At::Child, Dir::Next) => {
                self.origin.splice(0, 0, &[node]);
            }
            (_, dir) => {
                self.origin.insert_sibling(dir, node, true);
            }
        }
    }
    /// The caret that looks at the origin.
    pub fn rewound(self) -> Caret {
        match self.origin.sibling(self.dir.flip()) {
            Some(before) => Caret::sibling(before, self.dir),
            None => Caret { origin: self.origin.parent().unwrap_or(ROOT), at: At::Child, dir: self.dir },
        }
    }
    pub fn normalized(self) -> Caret {
        let mut caret = self;
        while caret.is_child() {
            match caret.adjacent_child() {
                Some(next) if next.is_child() => caret = next,
                _ => break,
            }
        }
        if caret.origin.is_text() {
            return match caret.at {
                At::Text(_) => caret,
                _ => Caret::text(caret.origin, caret.dir, text_end(caret.origin, caret.dir)),
            };
        }
        match caret.node().filter(|node| node.is_text()) {
            Some(text) => Caret::text(text, caret.dir, text_end(text, caret.dir.flip())),
            None => caret,
        }
    }
    /// In a text that goes on in its direction.
    pub fn can_extend(self) -> bool {
        self.text_offset().is_some_and(|offset| offset != text_end(self.origin, self.dir))
    }
    /// Before its index among the parent's children.
    pub fn at_index(parent: Key, index: i32, dir: Dir) -> Caret {
        let size = parent.size();
        let offset = index.clamp(0, size) - (dir == Dir::Next) as i32;
        match parent.child_at(offset) {
            Some(origin) => Caret::sibling(origin, dir),
            None => Caret { origin: parent, at: At::Child, dir },
        }
    }
    /// Which comes first; both look forward.
    pub fn order(self, other: Caret) -> Ordering {
        match common_ancestor(self.origin, other.origin) {
            Common::Same => {
                let rank = |caret: Caret| match caret.at {
                    At::Text(offset) => (0, offset),
                    At::Child => (1, 0),
                    At::Sibling => (2, 0),
                };
                rank(self).cmp(&rank(other))
            }
            Common::Ancestor if self.is_child() => Ordering::Less,
            Common::Ancestor => Ordering::Greater,
            Common::Descendant if other.is_child() => Ordering::Greater,
            Common::Descendant => Ordering::Less,
            Common::Branch(_, a, b) => {
                let (mut from_a, mut from_b) = (Some(a), Some(b));
                while let (Some(at_a), Some(at_b)) = (from_a, from_b) {
                    if at_a == b {
                        return Ordering::Less;
                    }
                    if at_b == a {
                        return Ordering::Greater;
                    }
                    (from_a, from_b) = (at_a.next(), at_b.next());
                }
                if from_a.is_none() {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
            Common::None => Ordering::Less,
        }
    }
}

pub enum Common {
    None,
    Same,
    /// The first holds the second.
    Ancestor,
    Descendant,
    /// Their ancestor, and its two children they lie in.
    Branch(Key, Key, Key),
}

pub fn common_ancestor(a: Key, b: Key) -> Common {
    if a == b {
        return Common::Same;
    }
    // From the innermost element out, with the child one came from.
    let way = |start: Key| {
        let first = if start.is_element() { (Some(start), None) } else { (start.parent(), Some(start)) };
        std::iter::successors(Some(first), |(parent, _)| parent.map(|parent| (parent.parent(), Some(parent))))
            .map_while(|(parent, child)| Some((parent?, child)))
    };
    let from_a: FxHashMap<Key, Option<Key>> = way(a).collect();
    for (parent, child) in way(b) {
        if let Some(from_a) = from_a.get(&parent) {
            return match (from_a, child) {
                (None, _) => Common::Ancestor,
                (_, None) => Common::Descendant,
                (Some(a), Some(b)) => Common::Branch(parent, *a, b),
            };
        }
    }
    Common::None
}

/// A stretch of a text; negative goes backwards.
#[derive(Clone, Copy, Debug)]
pub struct Slice {
    pub caret: Caret,
    pub distance: i32,
}
impl Slice {
    pub fn ends(&self) -> (i32, i32) {
        let offset = self.caret.text_offset().unwrap_or(0);
        let other = offset + self.distance;
        (offset.min(other), offset.max(other))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CaretRange {
    pub anchor: Caret,
    pub focus: Caret,
}

impl CaretRange {
    pub fn new(anchor: Caret, focus: Caret) -> Self {
        Self { anchor, focus }
    }
    /// From here to the end of everything.
    pub fn to_end(anchor: Caret) -> Self {
        let root = Caret { origin: ROOT, at: At::Child, dir: anchor.dir.flip() };
        Self::new(anchor, root.towards(anchor.dir))
    }
    pub fn dir(&self) -> Dir {
        self.anchor.dir
    }
    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.focus
    }
    pub fn towards(self, dir: Dir) -> Self {
        if self.dir() == dir {
            self
        } else {
            Self::new(self.focus.towards(dir), self.anchor.towards(dir))
        }
    }
    /// The parts of the texts it begins and ends in.
    pub fn text_slices(&self) -> [Option<Slice>; 2] {
        let (anchor, focus) = (self.anchor, self.focus);
        if let (Some(from), Some(to)) = (anchor.text_offset(), focus.text_offset()) {
            if anchor.same_node(focus) {
                return [Some(Slice { caret: anchor, distance: to - from }), None];
            }
        }
        let slice = |caret: Caret, dir: Dir| {
            let offset = caret.text_offset()?;
            Some(Slice { caret, distance: text_end(caret.origin, dir) - offset })
        };
        [slice(anchor, anchor.dir), slice(focus, focus.dir.flip())]
    }
    /// The carets passed on the way, without the texts it begins and ends in.
    pub fn carets(&self) -> impl Iterator<Item = Caret> {
        let focus = self.focus;
        let anchor = if self.anchor.text_offset().is_some() { self.anchor.as_sibling() } else { self.anchor };
        let step = move |caret: Caret| {
            if caret.same_node(focus) {
                return None;
            }
            caret.adjacent_child().or_else(|| caret.parent_caret())
        };
        let in_text = focus.text_offset().is_some();
        let first = if anchor.same_node(focus) { None } else { step(anchor) };
        // One step ahead, as the caller may take the present node away.
        let mut state = first;
        std::iter::from_fn(move || {
            let now = state.filter(|caret| !(in_text && focus.same_node(*caret)))?;
            state = step(now);
            Some(now)
        })
    }
}
