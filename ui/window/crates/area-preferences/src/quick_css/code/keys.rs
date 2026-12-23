// SPDX-License-Identifier: AGPL-3.0-or-later

//! The keys of the code field, as in the key maps of CodeMirror and `QuickCssEditor.tsx`.

use super::buffer::{Buffer, Change, Kind, Selected, Selection};
use super::commands::{self, Edit, Reach};
use super::tree::{Kind as Css, Tree};
use super::view::{After, Command, Editor};
use std::rc::Rc;
use view::prelude::*;
use view::web;

/// The letter without Shift, for the keys that have another with it.
fn base_key(event: &web::KeyboardEvent) -> String {
    let key = event.key();
    match event.code().as_str() {
        "BracketLeft" => "[".to_owned(),
        "BracketRight" => "]".to_owned(),
        "Backslash" => "\\".to_owned(),
        _ if key.chars().count() == 1 => key.to_lowercase(),
        _ => key,
    }
}

impl Editor {
    pub(super) fn listen_to_keys(self: &Rc<Self>) {
        let press = self.with(|editor, event: web::KeyboardEvent| {
            if event.is_composing() || editor.composing.get() || event.default_prevented() {
                return;
            }
            // Ctrl and Alt together are AltGr, with which brackets are typed on many keyboards.
            if !event.get_modifier_state("AltGraph") && editor.press(&event) {
                event.prevent_default();
                event.stop_propagation();
            }
        });
        self.listeners.borrow_mut().push(Listener::new(&self.content(), "keydown", press));
    }

    /// Whether the key did something.
    fn press(self: &Rc<Self>, event: &web::KeyboardEvent) -> bool {
        let key = base_key(event);
        let raw = event.key();
        let (ctrl, alt, shift) = (event.ctrl_key() || event.meta_key(), event.alt_key(), event.shift_key());
        if self.completing.press(self, &raw, ctrl, alt, shift) {
            return true;
        }
        let command = match (ctrl, alt, shift, &*key) {
            (true, false, false, "s") => Some(Command::Save),
            (true, false, true, "f") => Some(Command::Format),
            (true, false, true, "o") => Some(Command::Outline),
            (true, false, true, "c") => Some(Command::PickElement),
            _ => None,
        };
        if let Some(command) = command {
            (self.hooks.command)(command);
            return true;
        }
        if self.press_edit(ctrl, alt, shift, &key) || self.press_move(ctrl, alt, shift, &key) {
            return true;
        }
        match (ctrl, alt, shift, &*key) {
            (false, true, false, "Enter") => self.open_color_at_cursor(),
            (true, false, false, "i") => {
                if !self.show_info_at_cursor() {
                    self.select_around();
                }
                true
            }
            (true, false, false, "z") => {
                self.step(true);
                true
            }
            (true, false, false, "y") | (true, false, true, "z") => {
                self.step(false);
                true
            }
            (true, false, false, "f") => {
                self.panels.open_search(self);
                true
            }
            (false, false, _, "F3") | (true, false, _, "g") => {
                self.find(!shift);
                true
            }
            (true, true, false, "g") => {
                self.panels.open_go_to_line(self);
                true
            }
            (true, false, true, "l") => {
                self.select_same();
                true
            }
            (true, false, true, "m") => {
                self.panels.open_problems(self);
                true
            }
            (false, false, false, "F8") => self.next_problem(),
            (true, false, true, "[") => {
                self.fold_at_cursor();
                true
            }
            (true, false, true, "]") => {
                self.unfold_at_cursor();
                true
            }
            (true, true, false, "[" | "]") => {
                self.fold_all(key == "[");
                true
            }
            (true, false, false, "m") => {
                self.tab_leaves.set(!self.tab_leaves.get());
                true
            }
            (false, false, false, "Escape") => self.escape(),
            _ => false,
        }
    }

    fn press_edit(self: &Rc<Self>, ctrl: bool, alt: bool, shift: bool, key: &str) -> bool {
        let indent = self.indent();
        let tree = self.tree();
        let edit = {
            let buffer = self.buffer.borrow();
            match (ctrl, alt, shift, key) {
                (false, false, _, "Tab") if !self.tab_leaves.get() => {
                    Some(if shift { commands::indent_less(&buffer, &indent) } else { commands::indent_more(&buffer, &indent) })
                }
                (false, false, _, "Enter") => Some(commands::new_line(&buffer, &tree, &indent)),
                (true, false, false, "Enter") => Some(commands::blank_line(&buffer, &tree, &indent)),
                (_, false, _, "Backspace" | "Delete") => {
                    let by = if ctrl { Reach::Word } else { Reach::Letter };
                    let selected = buffer.selection.ranges.iter().any(|range| !range.is_empty());
                    let edit = commands::delete(&buffer, key == "Delete", by, &indent);
                    drop(buffer);
                    if let Some(edit) = edit {
                        self.completing.expect_typing();
                        self.apply(edit, After::default());
                        if selected {
                            self.announce(&super::phrases::phrase(super::phrases::Phrase::SelectionDeleted));
                        }
                        self.completing.typed(self, "");
                    }
                    return true;
                }
                (true, false, false, "[") => Some(commands::indent_less(&buffer, &indent)),
                (true, false, false, "]") => Some(commands::indent_more(&buffer, &indent)),
                (true, true, false, "\\") => Some(indent_lines(&buffer, &tree, &indent.unit())),
                (true, false, _, "/") => Some(commands::toggle_comment(&buffer)),
                (false, true, true, "a") => Some(block_comment(&buffer)),
                (true, false, true, "k") => Some(commands::delete_lines(&buffer)),
                (false, true, _, "ArrowUp" | "ArrowDown") => {
                    let down = key == "ArrowDown";
                    // On a number it is made larger or smaller.
                    let step = if shift { 10.0 } else { 1.0 };
                    let number = commands::step_number(&buffer, &tree, if down { -step } else { step });
                    number.or_else(|| if shift { Some(commands::copy_lines(&buffer, down)) } else { commands::move_lines(&buffer, down) })
                }
                (true, true, false, "ArrowUp" | "ArrowDown") => {
                    match commands::step_number(&buffer, &tree, if key == "ArrowDown" { -0.1 } else { 0.1 }) {
                        None => return false,
                        step => step,
                    }
                }
                _ => return false,
            }
        };
        if let Some(edit) = edit {
            self.apply(edit, After::default());
        }
        true
    }

    fn press_move(self: &Rc<Self>, ctrl: bool, alt: bool, shift: bool, key: &str) -> bool {
        let forward = matches!(key, "ArrowRight" | "ArrowDown" | "End" | "PageDown");
        match (ctrl, alt, key) {
            (true, true, "ArrowUp" | "ArrowDown") => self.add_cursor(forward),
            (_, false, "ArrowLeft" | "ArrowRight") => {
                let by = if ctrl { Reach::Word } else { Reach::Letter };
                self.move_each(shift, |buffer, range| {
                    // Without Shift a selection closes to its side.
                    if !range.is_empty() && !shift && !ctrl {
                        return if forward { range.to() } else { range.from() };
                    }
                    commands::reach(buffer, range.head, forward, by)
                });
            }
            (false, true, "ArrowLeft" | "ArrowRight") => {
                let tree = self.tree();
                self.move_each(shift, |_, range| beside(&tree, range.head, forward));
            }
            (false, false, "ArrowUp" | "ArrowDown") => self.move_vertically(shift, forward, None),
            (false, false, "PageUp" | "PageDown") => {
                let height = f64::from(self.scroller().client_height());
                self.move_vertically(shift, forward, Some((height - 40.0).max(20.0)));
            }
            (false, false, "Home" | "End") => {
                let ends: Vec<usize> = self.selection().ranges.iter().map(|range| self.row_end(range.head, forward)).collect();
                let index = std::cell::Cell::new(0);
                self.move_each(shift, |_, _| ends[index.replace(index.get() + 1)]);
            }
            (true, false, "Home" | "End") => self.move_each(shift, |buffer, _| if forward { buffer.text.len() } else { 0 }),
            (true, false, "a") => {
                let length = self.buffer.borrow().text.len();
                self.select_without_scroll(Selection::one(0, length));
            }
            (false, true, "l") => {
                let selection = commands::select_lines(&self.buffer.borrow());
                self.select(selection);
            }
            (true, false, "d") => {
                let next = commands::select_next_occurrence(&self.buffer.borrow());
                if let Some(next) = next {
                    self.select(next);
                }
            }
            (true, false, "\\") if shift => {
                let tree = self.tree();
                self.move_each(false, |buffer, range| match commands::matching_bracket(buffer, &tree, range.head) {
                    // To the same side of the other one.
                    Some((at, Some(other))) if other > at => other + 1,
                    Some((_, Some(other))) => other,
                    _ => range.head,
                });
            }
            _ => return false,
        }
        true
    }

    fn move_each(&self, extend: bool, to: impl Fn(&Buffer, Selected) -> usize) {
        let selection = {
            let buffer = self.buffer.borrow();
            let ranges = buffer.selection.ranges.iter().map(|range| {
                let head = self.out_of_folds(range.head, to(&buffer, *range));
                Selected { anchor: if extend { range.anchor } else { head }, head }
            });
            Selection::of(ranges.collect(), buffer.selection.main)
        };
        self.select(selection);
    }
    /// What is folded up is gone over in one step.
    fn out_of_folds(&self, from: usize, to: usize) -> usize {
        let folds = self.folds.borrow();
        let fold = folds.iter().find(|fold| fold.start < to && to < fold.end);
        fold.map_or(to, |fold| if to > from { fold.end } else { fold.start })
    }
    /// The next row on the screen, which may be of the same line.
    fn below(&self, place: usize, goal: f64, forward: bool, by: Option<f64>) -> usize {
        let page = self.page.borrow();
        let here = page.coords(place, true);
        let length = self.buffer.borrow().text.len();
        let height = here.bottom - here.top;
        for step in 1..12 {
            let far = by.unwrap_or(0.0) + height / 2.0 + f64::from(step) * height * 0.5;
            let y = if forward { here.middle() + far } else { here.middle() - far };
            let first = page.coords(0, true);
            let last = page.coords(length, false);
            if (!forward && y < first.top) || (forward && y > last.bottom) {
                if by.is_some() || (if forward { here.bottom >= last.bottom } else { here.top <= first.top }) {
                    return if forward { length } else { 0 };
                }
            }
            let left = page.content.get_bounding_client_rect().left();
            let found = page.place_at(left + goal, y);
            let rect = page.coords(found, true);
            if if forward { rect.top > here.top + 1.0 } else { rect.top < here.top - 1.0 } {
                return found;
            }
        }
        if forward { length } else { 0 }
    }
    fn goal_of(&self, place: usize) -> f64 {
        let page = self.page.borrow();
        page.coords(place, true).left - page.content.get_bounding_client_rect().left()
    }
    fn move_vertically(&self, extend: bool, forward: bool, by: Option<f64>) {
        let selection = self.selection();
        let goal = self.goal.get().unwrap_or_else(|| self.goal_of(selection.main().head));
        let ranges = selection.ranges.iter().map(|range| {
            let from = if extend || range.is_empty() { range.head } else if forward { range.to() } else { range.from() };
            let head = self.below(from, if *range == selection.main() { goal } else { self.goal_of(from) }, forward, by);
            Selected { anchor: if extend { range.anchor } else { head }, head }
        });
        let moved = Selection::of(ranges.collect(), selection.main);
        self.select(moved);
        self.goal.set(Some(goal));
    }
    fn add_cursor(&self, forward: bool) {
        let selection = self.selection();
        let mut ranges = selection.ranges.clone();
        for range in &selection.ranges {
            ranges.push(Selected::at(self.below(range.head, self.goal_of(range.head), forward, None)));
        }
        let main = ranges.len() - 1;
        self.select(Selection::of(ranges, main));
    }
    /// The end of the row on the screen, then that of the line; back it stops before the first letter.
    fn row_end(&self, place: usize, forward: bool) -> usize {
        let page = self.page.borrow();
        let content = page.content.get_bounding_client_rect();
        let x = if forward { content.right() } else { content.left() };
        let row = page.place_at(x, page.coords(place, !forward).middle());
        let whole = commands::reach(&self.buffer.borrow(), place, forward, Reach::Line);
        let line = page.line_at(place);
        if forward {
            return if row > place && row < line.to { row } else { line.to.max(place) };
        }
        if row < place && row > line.from { row } else { whole }
    }

    fn select_around(&self) {
        let selection = {
            let tree = self.tree.borrow();
            let selection = self.selection();
            let ranges = selection.ranges.iter().map(|range| {
                let around = tree.up(tree.at(range.head, false)).map(|index| tree.nodes[index]);
                let mut around = around.filter(|node| node.from <= range.from() && range.to() <= node.to);
                let next = around.find(|node| node.to - node.from > range.to() - range.from());
                next.map_or(*range, |node| Selected { anchor: node.from, head: node.to })
            });
            Selection::of(ranges.collect(), selection.main)
        };
        self.select_without_scroll(selection);
    }
    fn escape(self: &Rc<Self>) -> bool {
        if self.tooltips.close_at_cursor() || self.panels.close_search(self) {
            return true;
        }
        let selection = self.selection();
        if selection.ranges.len() > 1 {
            let main = selection.main();
            self.select(Selection::one(main.anchor, main.head));
            return true;
        }
        if !selection.main().is_empty() {
            self.select(Selection::cursor(selection.main().head));
            return true;
        }
        false
    }
}

/// Over the next part of the CSS, or out of the one the cursor is in.
fn beside(tree: &Tree, place: usize, forward: bool) -> usize {
    let holder = tree.at(place, !forward);
    let inside = tree.children(holder).map(|index| tree.nodes[index]);
    let next = if forward {
        inside.into_iter().find(|node| node.to > place && node.kind != Css::Punctuation)
    } else {
        inside.filter(|node| node.from < place && node.kind != Css::Punctuation).last()
    };
    let node = next.unwrap_or(tree.nodes[holder]);
    if forward { node.to } else { node.from }
}

fn block_comment(buffer: &Buffer) -> Edit {
    let mut changes = Vec::new();
    for range in &buffer.selection.ranges {
        let (from, to) = (range.from(), range.to());
        let text = &buffer.text[from..to];
        if text.len() >= 4 && text.starts_with("/*") && text.ends_with("*/") {
            let inside = &text[2..text.len() - 2];
            let inside = inside.strip_prefix(' ').unwrap_or(inside);
            changes.push(Change::new(from, to, inside.strip_suffix(' ').unwrap_or(inside)));
        } else {
            changes.push(Change::new(from, to, format!("/* {text} */")));
        }
    }
    Edit { changes, selection: None, kind: Kind::Other }
}

/// Each line of the selection as far in as its block says.
fn indent_lines(buffer: &Buffer, tree: &Tree, unit: &str) -> Edit {
    let mut changes: Vec<Change> = Vec::new();
    for range in &buffer.selection.ranges {
        let mut start = buffer.line_start(range.from());
        while start <= range.to() {
            let line = buffer.line(start);
            let old = commands::indent_of(line).len();
            let closes = usize::from(line[old..].starts_with('}'));
            let blocks = tree.nodes.iter().filter(|node| matches!(node.kind, Css::Block | Css::KeyframeList));
            let depth = blocks.filter(|node| node.from < start && start + old < node.to).count();
            let depth = depth - closes.min(depth);
            let new = if line.trim().is_empty() { String::new() } else { unit.repeat(depth) };
            if line[..old] != new && changes.last().is_none_or(|last| last.from < start) {
                changes.push(Change::new(start, start + old, new));
            }
            start = buffer.line_end(start) + 1;
        }
    }
    Edit { changes, selection: None, kind: Kind::Other }
}
