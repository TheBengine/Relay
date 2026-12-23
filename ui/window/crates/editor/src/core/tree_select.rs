// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalNode.ts, nodes/LexicalElementNode.ts and nodes/LexicalTextNode.ts

use super::node::{Key, Mode, ROOT};
use super::selection::{PointKind, RangeSel};
use super::tree::Dir;
use super::update;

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
