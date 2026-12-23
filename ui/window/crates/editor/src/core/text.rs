// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/nodes/LexicalTextNode.ts

//! What only texts can do.

use super::node::{Body, Key, Mode, TextBody};
use super::selection::PointKind;
use super::update;
use super::wide::Wide;
use std::rc::Rc;

impl Key {
    fn write_text(self, f: impl FnOnce(&mut TextBody)) -> Key {
        self.write(|node| {
            if let Body::Text(body) = &mut node.body {
                f(body);
            }
        })
    }
    /// What it holds, also where that is not what it counts as.
    pub(super) fn raw_text(self) -> Wide {
        self.read(|node| node.text().map(|body| body.text.clone()).unwrap_or_default())
    }
    pub fn format(self) -> u32 {
        self.read(|node| node.text().map_or(0, |body| body.format))
    }
    pub fn style(self) -> Rc<str> {
        self.read(|node| node.text().map(|body| body.style.clone()).unwrap_or_default())
    }
    pub fn is_token(self) -> bool {
        self.mode() == Mode::Token
    }
    pub fn is_segmented(self) -> bool {
        self.mode() == Mode::Segmented
    }
    pub(super) fn is_token_or_tab(self) -> bool {
        self.is_token() || self.is::<super::node::Tab>()
    }
    pub(super) fn is_token_or_segmented(self) -> bool {
        self.is_token_or_tab() || self.is_segmented()
    }
    pub fn is_unmergeable(self) -> bool {
        self.read(|node| node.text().is_some_and(|body| body.unmergeable))
    }
    pub fn is_simple_text(self) -> bool {
        self.kind() == "text" && self.mode() == Mode::Normal
    }
    pub fn is_composing(self) -> bool {
        update::composition_key() == Some(self)
    }
    pub fn set_format(self, format: u32) -> Key {
        self.write_text(|body| body.format = format)
    }
    pub fn set_style(self, style: Rc<str>) -> Key {
        self.write_text(|body| body.style = style)
    }
    pub fn set_unmergeable(self, unmergeable: bool) -> Key {
        self.write_text(|body| body.unmergeable = unmergeable)
    }
    pub fn set_mode(self, mode: Mode) -> Key {
        if self.mode() == mode {
            return self;
        }
        self.write_text(|body| body.mode = mode)
    }
    pub fn set_text(self, text: impl Into<Wide>) -> Key {
        let text = text.into();
        if self.raw_text() == text {
            return self;
        }
        self.write_text(|body| body.text = text)
    }
    pub fn splice_text(self, offset: i32, delete: i32, insert: &Wide, move_selection: bool) -> Key {
        if let Some(selection) = update::selection().filter(|_| move_selection) {
            let end = offset + insert.len();
            selection.set_text_range(self, end, self, end);
        }
        let text = self.raw_text().splice(offset, delete, insert);
        self.write_text(|body| body.text = text)
    }

    pub fn split_text(self, offsets: &[i32]) -> Vec<Key> {
        let text = self.text_content();
        if text.is_empty() {
            return Vec::new();
        }
        let mut ends = offsets.to_vec();
        ends.sort_unstable();
        ends.push(text.len());
        let (mut parts, mut start) = (Vec::new(), 0);
        for end in ends {
            if end > start && start < text.len() {
                parts.push(text.slice(start, end));
                start = end;
            }
        }
        if parts.len() == 1 {
            return vec![self];
        }
        let Some(body) = self.get().and_then(|node| node.text().cloned()) else { return vec![self] };
        let (parent, was_composing) = (self.parent(), self.is_composing());
        let selection = update::selection();
        let own = |point: &super::selection::Point| point.kind() == PointKind::Text && point.key() == self;
        let (mut start_point, mut end_point) = (None, None);
        if let Some(selection) = &selection {
            let (start, end) = selection.in_order();
            (start_point, end_point) = (Some(start).filter(own), Some(end).filter(own));
        }
        let make = |part: Wide| {
            let text = Key::text(part);
            text.write_text(|new| {
                (new.format, new.style, new.unmergeable) = (body.format, body.style.clone(), body.unmergeable)
            })
        };
        let replaced = body.mode == Mode::Segmented;
        let count = parts.len() as i32;
        let mut nodes = Vec::with_capacity(parts.len());
        for part in parts {
            if nodes.is_empty() {
                nodes.push(if replaced { make(part) } else { self.set_text(part) });
                continue;
            }
            let node = make(part);
            // As the source has it, which looks at the key the text had before.
            if was_composing {
                update::set_composition_key(Some(node));
            }
            nodes.push(node);
        }
        let (old_start, old_end) = (start_point.as_ref().map(|p| p.offset()), end_point.as_ref().map(|p| p.offset()));
        let mut start = 0;
        for node in &nodes {
            if start_point.is_none() && end_point.is_none() {
                break;
            }
            let end = start + node.text_size();
            if let Some((point, offset)) = start_point.clone().zip(old_start) {
                if (start..=end).contains(&offset) {
                    point.set(*node, offset - start, PointKind::Text);
                    if offset < end {
                        start_point = None;
                    }
                }
            }
            if let Some((point, offset)) = end_point.clone().zip(old_end) {
                if (start..=end).contains(&offset) {
                    point.set(*node, offset - start, PointKind::Text);
                    break;
                }
            }
            start = end;
        }
        if let Some(parent) = parent {
            self.mark_siblings_dirty();
            let index = self.index();
            if replaced {
                parent.splice(index, 0, &nodes);
                self.remove(false);
            } else {
                parent.splice(index, 1, &nodes);
            }
            if let Some(selection) = &selection {
                selection.children_changed(parent, index, count - 1);
            }
        }
        nodes
    }

    pub fn merge_with_sibling(self, target: Key) -> Key {
        let target_first = self.prev() == Some(target);
        let text = self.raw_text();
        if target.is_composing() {
            update::set_composition_key(Some(self));
        }
        if let Some(selection) = update::selection() {
            for point in selection.points().into_iter().filter(|point| point.key() == target) {
                if point.kind() == PointKind::Text {
                    let shift = if target_first { 0 } else { text.len() };
                    point.set(self, point.offset() + shift, PointKind::Text);
                } else if point.offset() > target.index() {
                    point.set(target, point.offset() - 1, PointKind::Element);
                }
            }
        }
        let other = target.raw_text();
        self.set_text(if target_first { other.concat(&text) } else { text.concat(&other) });
        self.mark_dirty();
        target.remove(false);
        self
    }
}
