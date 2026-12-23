// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalSelection.ts

//! Writing at the selection.

use super::caret::Caret;
use super::node::{Key, Mode, Paragraph, ROOT};
use super::range;
use super::selection::{PointKind, RangeSel};
use super::tree::Dir;
use super::update::{self, Active};
use super::wide::Wide;
use std::rc::Rc;

impl RangeSel {
    pub fn remove_text(&self) {
        let was_current = self.is_current();
        let anchor = self.anchor.key();
        self.set_carets(range::remove_text(self.carets()));
        if self.is_collapsed() {
            self.refresh_format(Some(anchor));
        }
        if was_current && !self.is_current() {
            update::set_selection(Some(self.clone()));
        }
    }
    pub fn insert_text(&self, text: impl Into<Wide>) {
        self.write_text(&text.into());
    }

    /// Gives an anchor between nodes a text to write in.
    fn enter_text(&self, format: u32, style: &Rc<str>) {
        let element = self.anchor.key();
        let child = element.child_at(self.anchor.offset());
        let text = Key::text("").set_format(format).set_style(style.clone());
        let was_collapsed = self.is_collapsed();
        match child {
            Some(child) if child.is::<Paragraph>() => {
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

    fn write_text(&self, text: &Wide) {
        let (mut format, mut style) = (self.format(), self.style());
        if !self.is_collapsed() {
            let first = if self.focus.is_before(&self.anchor) { self.focus.key() } else { self.anchor.key() };
            if first.is_text() {
                (format, style) = (first.format(), first.style());
            }
            self.remove_text();
            self.set_look(format, &style);
            if text.is_empty() {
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
            return self.write_elsewhere(node, parent, text, format, &style);
        }
        if text.is_empty() {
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
    fn write_elsewhere(&self, node: Key, parent: Key, text: &Wide, format: u32, style: &Rc<str>) {
        let (offset, size) = (self.anchor.offset(), node.text_size());
        if node.is_segmented() && offset != 0 && offset != size {
            if update::composition_key().is_some() {
                node.set_mode(Mode::Normal).set_format(format).set_style(style.clone());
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
            if !text.is_empty() {
                self.write_text(text);
            }
            return;
        }
        if text.is_empty() {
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
            return self.write_text(text);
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
