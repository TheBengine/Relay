// SPDX-License-Identifier: AGPL-3.0-or-later

//! The list of suggestions under the cursor, with the elements of `@codemirror/autocomplete`, and
//! the places to fill in of what was put in.

use super::buffer::{mapped, Change, Kind, Selected, Selection};
use super::commands::{indent_of, Edit};
use super::completions::{complete, Choice, Info, Put, FLX};
use super::page::{attribute, style, Rect};
use super::phrases::{phrase, Phrase};
use super::snippets::instantiate;
use super::super::app_highlights::show_app_highlights;
use super::super::selectors::find_selector_matches;
use super::super::variable_info::{current_variable_value, is_color_variable, swatch, variable_info};
use super::tooltips::place_beside;
use super::view::{After, Editor};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use view::prelude::*;
use view::web;

const TYPING_DELAY_MS: i32 = 100;
/// So that a list that has just come does not take an Enter that was meant for the text.
const INTERACTION_DELAY_MS: f64 = 75.0;
const MOST_ROWS: usize = 100;

struct Open {
    choices: Vec<Choice>,
    /// Where the text began that it was opened for.
    limit: usize,
    explicit: bool,
    selected: usize,
    since: f64,
    dom: HtmlElement,
    list: HtmlElement,
    info: Option<HtmlElement>,
    rows: Range<usize>,
    flx: Option<Cleanup>,
    _listener: Listener,
}
struct Fields {
    places: Vec<Range<usize>>,
    now: usize,
}

#[derive(Default)]
pub struct Completing {
    open: RefCell<Option<Open>>,
    timer: RefCell<Option<Timer>>,
    fields: RefCell<Option<Fields>>,
    /// The change that comes now is from typing.
    typing: Cell<bool>,
}

fn rows_around(total: usize, selected: usize) -> Range<usize> {
    if total <= MOST_ROWS {
        return 0..total;
    }
    if selected <= total / 2 {
        let start = selected / MOST_ROWS * MOST_ROWS;
        return start..(start + MOST_ROWS).min(total);
    }
    let after = (total - selected).div_ceil(MOST_ROWS) * MOST_ROWS;
    total.saturating_sub(after)..total - (after - MOST_ROWS)
}

impl Completing {
    pub fn expect_typing(&self) {
        self.typing.set(true);
    }
    /// The places to fill in, to be marked.
    pub fn fields(&self) -> Vec<Range<usize>> {
        self.fields.borrow().as_ref().map(|fields| fields.places.clone()).unwrap_or_default()
    }
    pub fn text_changed(&self, changes: &[Change]) {
        if let Some(fields) = &mut *self.fields.borrow_mut() {
            for place in &mut fields.places {
                *place = mapped(changes, place.start, false)..mapped(changes, place.end, true);
            }
        }
        if !self.typing.get() {
            self.timer.take();
            self.remove();
        }
    }
    pub fn selection_changed(&self, editor: &Editor) {
        self.timer.take();
        self.close(editor);
        let selection = editor.selection();
        let inside = |fields: &Fields| {
            let place = &fields.places[fields.now];
            selection.ranges.iter().all(|range| place.start <= range.from() && range.to() <= place.end)
        };
        if self.fields.borrow().as_ref().is_some_and(|fields| !inside(fields)) {
            self.fields.take();
            editor.refresh_marks();
        }
    }
    pub fn focus_lost(&self, editor: &Editor) {
        self.timer.take();
        self.close(editor);
    }
    fn remove(&self) {
        if let Some(open) = self.open.take() {
            open.dom.remove();
            // The press on it may still be running.
            view::queue_microtask(move || drop(open));
        }
    }
    pub fn close(&self, editor: &Editor) {
        self.remove();
        for name in ["aria-activedescendant", "aria-controls", "aria-haspopup"] {
            let _ = editor.content().remove_attribute(name);
        }
    }

    /// After letters were typed, or with "" taken away.
    pub fn typed(&self, editor: &Rc<Editor>, text: &str) {
        self.typing.set(false);
        let head = editor.selection().main().head;
        let open = self.open.borrow().as_ref().map(|open| (open.explicit, head >= open.limit));
        match open {
            Some((explicit, true)) => self.show(editor, explicit),
            Some((_, false)) => self.close(editor),
            None if text.is_empty() || !editor.options.borrow().complete_while_typing => {
                self.timer.take();
            }
            None => {
                let this = editor.weak();
                self.timer.replace(Some(Timer::after(TYPING_DELAY_MS, move || {
                    if let Some(editor) = this.upgrade() {
                        editor.completing.show(&editor, false);
                    }
                })));
            }
        }
    }

    fn show(&self, editor: &Rc<Editor>, explicit: bool) {
        self.timer.take();
        let selection = editor.selection();
        let choices = if editor.is_read_only() || !selection.main().is_empty() { Vec::new() } else {
            complete(&editor.text(), &editor.tree(), selection.main().head, explicit)
        };
        if choices.is_empty() {
            return self.close(editor);
        }
        let mut open = self.open.borrow_mut();
        let from = choices.iter().map(|choice| choice.from).min().unwrap_or_default();
        match &mut *open {
            Some(open) => {
                let old = open.choices.get(open.selected).filter(|_| open.selected > 0).map(|choice| choice.completion.clone());
                open.selected = choices.iter().position(|choice| Some(&choice.completion) == old.as_ref()).unwrap_or(0);
                open.choices = choices;
            }
            None => {
                let dom = editor.make("div", "cm-tooltip-autocomplete cm-tooltip cm-tooltip-below");
                let press = editor.with(|editor, event: web::MouseEvent| {
                    event.prevent_default();
                    let target = event.target().map(|target| target.unchecked_into::<web::Element>());
                    let row = target.and_then(|target| target.closest("li").ok().flatten());
                    let index = row.and_then(|row| row.id().rsplit('-').next().and_then(|index| index.parse().ok()));
                    if let Some(index) = index {
                        editor.completing.accept(editor, index);
                    }
                });
                let listener = Listener::new(&dom, "mousedown", press);
                let _ = editor.root().append_child(&dom);
                *open = Some(Open {
                    choices,
                    limit: selection.main().head,
                    explicit,
                    selected: 0,
                    since: js_sys::Date::now(),
                    list: editor.make("ul", ""),
                    dom,
                    info: None,
                    rows: 0..0,
                    flx: None,
                    _listener: listener,
                });
            }
        }
        if let Some(open) = &mut *open {
            open.limit = open.limit.min(selection.main().head).max(from);
            open.rows = rows_around(open.choices.len(), open.selected);
            draw_rows(editor, open);
            show_selected(editor, open);
        }
        drop(open);
        self.place(editor);
    }
    pub fn place(&self, editor: &Editor) {
        if let Some(open) = &*self.open.borrow() {
            let from = open.choices.iter().map(|choice| choice.from).min().unwrap_or_default();
            place_beside(&open.dom, editor.page.borrow().coords(from, true), false);
            place_info(open);
        }
    }

    pub fn press(&self, editor: &Rc<Editor>, key: &str, ctrl: bool, alt: bool, shift: bool) -> bool {
        if (key, ctrl, alt, shift) == (" ", true, false, false) {
            self.show(editor, true);
            return true;
        }
        if ctrl || alt {
            return false;
        }
        if self.fields.borrow().is_some() {
            match key {
                "Tab" => return self.next_field(editor, !shift),
                "Escape" if self.open.borrow().is_none() => {
                    self.fields.take();
                    editor.refresh_marks();
                    return true;
                }
                _ => {}
            }
        }
        if shift || self.open.borrow().is_none() {
            return false;
        }
        let forward = matches!(key, "ArrowDown" | "PageDown");
        match key {
            "ArrowDown" | "ArrowUp" => self.step(editor, forward, false),
            "PageDown" | "PageUp" => self.step(editor, forward, true),
            "Enter" => {
                let ready = self.open.borrow().as_ref().filter(|open| js_sys::Date::now() - open.since >= INTERACTION_DELAY_MS).map(|open| open.selected);
                let Some(selected) = ready else { return false };
                self.accept(editor, selected);
            }
            "Escape" => self.close(editor),
            _ => return false,
        }
        true
    }
    fn step(&self, editor: &Editor, forward: bool, page: bool) {
        let mut open = self.open.borrow_mut();
        let Some(open) = &mut *open else { return };
        let count = open.choices.len();
        let mut step = 1;
        if page {
            let row = open.dom.query_selector("li").ok().flatten().map_or(1, |row| row.unchecked_into::<HtmlElement>().offset_height());
            step = (open.dom.offset_height() / row.max(1) - 1).max(1) as usize;
        }
        open.selected = match (forward, page) {
            (true, false) if open.selected + 1 >= count => 0,
            (false, false) if open.selected == 0 => count - 1,
            (true, _) => (open.selected + step).min(count - 1),
            (false, _) => open.selected.saturating_sub(step),
        };
        if !open.rows.contains(&open.selected) {
            open.rows = rows_around(count, open.selected);
            draw_rows(editor, open);
        }
        show_selected(editor, open);
        place_info(open);
    }

    fn accept(&self, editor: &Rc<Editor>, index: usize) {
        let choice = self.open.borrow().as_ref().and_then(|open| {
            let choice = open.choices.get(index)?;
            Some((choice.completion.clone(), choice.from))
        });
        self.close(editor);
        let Some((completion, from)) = choice else { return };
        let selection = editor.selection();
        let main = selection.main();
        let text = match &completion.put {
            Put::Label => completion.label.clone(),
            Put::Text(text) => text.clone(),
            Put::Snippet(template) => return self.put_snippet(editor, template, from..main.head),
        };
        // Every cursor that stands behind the same letters gets it.
        let length = main.head - from;
        let whole = editor.text();
        let changes: Vec<Change> = selection.ranges.iter().filter_map(|range| {
            let start = range.head.checked_sub(length)?;
            let same = range.is_empty() && whole.get(start..range.head) == Some(&whole[from..main.head]);
            same.then(|| Change::new(start, range.head, text.as_str()))
        }).collect();
        let ranges = selection.ranges.iter().map(|range| Selected::at(mapped(&changes, range.head, true)));
        let selection = Some(Selection::of(ranges.collect(), selection.main));
        editor.apply(Edit { changes, selection, kind: Kind::Other }, After::default());
        editor.focus();
    }
    fn put_snippet(&self, editor: &Rc<Editor>, template: &str, at: Range<usize>) {
        let (text, places) = {
            let buffer = editor.buffer.borrow();
            instantiate(template, indent_of(buffer.line(at.start)), &editor.indent().unit())
        };
        let places: Vec<Range<usize>> = places.into_iter().map(|place| place.start + at.start..place.end + at.start).collect();
        let selection = places.first().map(|first| Selection::one(first.start, first.end));
        self.fields.take();
        let changes = vec![Change::new(at.start, at.end, text)];
        editor.apply(Edit { changes, selection, kind: Kind::Other }, After::default());
        if places.len() > 1 {
            self.fields.replace(Some(Fields { places, now: 0 }));
            editor.refresh_marks();
        }
        editor.focus();
    }
    fn next_field(&self, editor: &Editor, forward: bool) -> bool {
        let next = {
            let mut fields = self.fields.borrow_mut();
            let Some(open) = &mut *fields else { return false };
            let next = if forward { open.now + 1 } else { open.now.wrapping_sub(1) };
            let Some(place) = open.places.get(next).cloned() else { return !forward };
            open.now = next;
            if next + 1 == open.places.len() {
                *fields = None;
            }
            place
        };
        editor.select(Selection::one(next.start, next.end));
        editor.refresh_marks();
        true
    }
}

fn draw_rows(editor: &Editor, open: &mut Open) {
    open.info.take().map(|info| info.remove()).unwrap_or_default();
    open.list.remove();
    let list = editor.make("ul", "");
    for (name, value) in [("id", "cm-ac-list"), ("role", "listbox"), ("aria-expanded", "true"), ("aria-label", &*phrase(Phrase::Completions))] {
        attribute(&list, name, value);
    }
    let document = editor.page.borrow().document.clone();
    for index in open.rows.clone() {
        let choice = &open.choices[index];
        let completion = &choice.completion;
        let row = editor.make("li", "");
        attribute(&row, "id", &format!("cm-ac-list-{index}"));
        attribute(&row, "role", "option");
        if completion.kind == "variable" && is_color_variable(&completion.label) {
            let value = current_variable_value(&completion.label);
            if !value.is_empty() {
                let _ = row.append_child(&swatch(&document, &value));
            }
        }
        let kinds: String = completion.kind.split(' ').map(|kind| format!(" cm-completionIcon-{kind}")).collect();
        let icon = editor.make("div", &format!("cm-completionIcon{kinds}"));
        attribute(&icon, "aria-hidden", "true");
        let _ = row.append_child(&icon);
        let label = editor.make("span", "cm-completionLabel");
        let shown: Vec<char> = completion.shown.as_ref().unwrap_or(&completion.label).chars().collect();
        let text = |range: Range<usize>| shown[range].iter().collect::<String>();
        let mut at = 0;
        for (from, to) in &choice.matched {
            if *from > at {
                let _ = label.append_with_str_1(&text(at..*from));
            }
            let _ = label.append_child(&editor.make_text("span", "cm-completionMatchedText", &text(*from..*to)));
            at = *to;
        }
        if at < shown.len() {
            let _ = label.append_with_str_1(&text(at..shown.len()));
        }
        let _ = row.append_child(&label);
        if let Some(detail) = &completion.detail {
            let _ = row.append_child(&editor.make_text("span", "cm-completionDetail", detail));
        }
        let _ = list.append_child(&row);
    }
    if open.rows.start > 0 {
        let _ = list.class_list().add_1("cm-completionListIncompleteTop");
    }
    if open.rows.end < open.choices.len() {
        let _ = list.class_list().add_1("cm-completionListIncompleteBottom");
    }
    let _ = open.dom.append_child(&list);
    open.list = list;
}

fn show_selected(editor: &Editor, open: &mut Open) {
    let children = open.list.children();
    for at in 0..children.length() {
        if let Some(row) = children.item(at) {
            if open.rows.start + at as usize == open.selected {
                attribute(&row, "aria-selected", "true");
                let (row, list) = (Rect::of_element(&row), Rect::of_element(&open.list));
                let off = (row.top - list.top).min(0.0) + (row.bottom - list.bottom).max(0.0);
                open.list.set_scroll_top(open.list.scroll_top() + off.round() as i32);
            } else {
                let _ = row.remove_attribute("aria-selected");
            }
        }
    }
    let content = editor.content();
    attribute(&content, "aria-haspopup", "listbox");
    attribute(&content, "aria-controls", "cm-ac-list");
    attribute(&content, "aria-activedescendant", &format!("cm-ac-list-{}", open.selected));
    if let Some(info) = open.info.take() {
        info.remove();
    }
    let completion = open.choices[open.selected].completion.clone();
    // The part of the window that has the name gets a frame.
    open.flx = None;
    if completion.kind == FLX {
        let value = completion.label.replace('\\', "\\\\").replace('"', "\\\"");
        let matches = find_selector_matches(&format!("[data-flx=\"{value}\"]")).filter(|matches| !matches.elements.is_empty());
        open.flx = matches.map(|matches| show_app_highlights(&matches.elements));
    }
    let document = editor.page.borrow().document.clone();
    let inside: web::Node = match &completion.info {
        Info::None => return,
        Info::Variable => variable_info(&document, &completion.label).unchecked_into(),
        Info::Text(text) => document.create_text_node(text).unchecked_into(),
    };
    let info = editor.make("div", "cm-tooltip cm-completionInfo");
    attribute(&info, "id", "cm-completionInfo-list");
    let _ = info.append_child(&inside);
    let _ = open.dom.append_child(&info);
    if let Some(row) = children.item((open.selected - open.rows.start) as u32) {
        attribute(&row, "aria-describedby", "cm-completionInfo-list");
    }
    open.info = Some(info);
}

/// Beside the list, or over or under it when it is narrow.
fn place_info(open: &Open) {
    let Some(info) = &open.info else { return };
    let row = open.list.query_selector("[aria-selected]").ok().flatten();
    let root = open.dom.owner_document().and_then(|document| document.document_element());
    let (Some(row), Some(root)) = (row, root) else { return };
    let (width, height) = (f64::from(root.client_width()), f64::from(root.client_height()));
    let (list, row, own) = (Rect::of_element(&open.dom), Rect::of_element(&row), Rect::of_element(info));
    if row.top > height.min(list.bottom) - 10.0 || row.bottom < list.top.max(0.0) + 10.0 {
        let _ = info.set_attribute("style", "top: -1e6px");
        return;
    }
    let (left_space, right_space) = (list.left, width - list.right);
    let (own_width, own_height) = (own.right - own.left, own.bottom - own.top);
    let left = right_space < own_width.min(left_space);
    let (side, offset, most, class);
    if own_width <= if left { left_space } else { right_space } {
        side = "top";
        offset = row.top.min(height - own_height).max(0.0) - list.top;
        most = f64::min(400.0, if left { left_space } else { right_space });
        class = if left { "left" } else { "right" };
    } else {
        most = f64::min(400.0, width - list.left - 30.0);
        class = "right-narrow";
        let below = height - list.bottom;
        if below >= own_height || below > list.top {
            side = "top";
            offset = row.bottom - list.top;
        } else {
            side = "bottom";
            offset = list.bottom - row.top;
        }
    }
    let _ = info.set_attribute("style", "");
    style(info, side, &format!("{offset}px"));
    style(info, "max-width", &format!("{most}px"));
    info.set_class_name(&format!("cm-tooltip cm-completionInfo cm-completionInfo-{class}"));
}

#[cfg(test)]
mod tests {
    use super::rows_around;

    #[test]
    fn a_long_list_is_shown_in_parts() {
        assert_eq!(rows_around(20, 3), 0..20);
        assert_eq!(rows_around(450, 120), 100..200);
        assert_eq!(rows_around(450, 449), 350..450);
        assert_eq!(rows_around(450, 300), 250..350);
    }
}
