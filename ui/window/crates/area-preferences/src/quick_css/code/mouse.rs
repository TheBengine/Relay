// SPDX-License-Identifier: AGPL-3.0-or-later

//! Selecting with the mouse, and dragging text to another place.

use super::buffer::{mapped, Buffer, Change, Kind, Selected, Selection};
use super::commands::{is_word, word_at, Edit};
use super::page::{style, Rect, SWATCH_FROM};
use super::view::{After, Editor};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web;

/// While the button is held.
struct Drag {
    start: Selected,
    /// How often it was pressed: letters, words or lines.
    clicks: i32,
    before: Vec<Selected>,
    /// With Alt: the corner of the rectangle.
    corner: Option<(f64, f64)>,
    last: Cell<(f64, f64)>,
    _listeners: RefCell<Vec<Listener>>,
    _scroll: Timer,
}

/// The letter, the word or the line there.
fn unit_at(buffer: &Buffer, place: usize, clicks: i32) -> Selected {
    match clicks {
        ..=1 => Selected::at(place),
        2 => {
            // Beside a word: the run of the same kind of letters.
            let run = |c: char| if is_word(c) { 2 } else if c.is_whitespace() { 1 } else { 3 };
            if let Some((anchor, head)) = word_at(buffer, place) {
                return Selected { anchor, head };
            }
            let kind = buffer.after(place).filter(|c| *c != '\n').or(buffer.before(place).filter(|c| *c != '\n')).map(run);
            let same = |c: &char| *c != '\n' && Some(run(*c)) == kind;
            let after: usize = buffer.text[place..].chars().take_while(same).map(char::len_utf8).sum();
            let before: usize = buffer.text[..place].chars().rev().take_while(same).map(char::len_utf8).sum();
            Selected { anchor: place - before, head: place + after }
        }
        _ => Selected { anchor: buffer.line_start(place), head: (buffer.line_end(place) + 1).min(buffer.text.len()) },
    }
}

impl Editor {
    pub(super) fn listen_to_mouse(self: &Rc<Self>) {
        let drag: Rc<RefCell<Option<Drag>>> = Rc::default();
        let content = self.content();
        let press = {
            let drag = drag.clone();
            self.with(move |editor, event: web::MouseEvent| editor.mouse_down(&event, &drag))
        };
        let click = self.with(|editor, event: web::MouseEvent| editor.click(&event));
        let gutter = self.with(|editor, event: web::MouseEvent| editor.press_gutter(&event));
        let alt = self.with(|editor, event: web::Event| {
            let held = js_sys::Reflect::get(&event, &"altKey".into()).is_ok_and(|held| held.is_truthy());
            style(&editor.content(), "cursor", if held && event.type_() != "keyup" { "crosshair" } else { "" });
        });
        let alt = Rc::new(alt);
        let document = self.page.borrow().document.clone();
        let mut listeners = self.listeners.borrow_mut();
        for kind in ["keydown", "keyup", "mousemove"] {
            let alt = alt.clone();
            listeners.push(Listener::new(&content, kind, move |event: web::Event| alt(event)));
        }
        listeners.push(Listener::new(&content, "mousedown", press));
        listeners.push(Listener::new(&content, "click", click));
        listeners.push(Listener::new(&self.page.borrow().gutters, "mousedown", gutter));
        let start = self.with(|editor, event: web::DragEvent| {
            let text = editor.selected_text();
            if let Some(data) = event.data_transfer() {
                let _ = data.set_data("Text", &text);
                data.set_effect_allowed("copyMove");
            }
        });
        listeners.push(Listener::new(&content, "dragstart", start));
        let over = self.with(|editor, event: web::DragEvent| {
            event.prevent_default();
            editor.show_drop(Some((f64::from(event.client_x()), f64::from(event.client_y()))));
        });
        listeners.push(Listener::new(&content, "dragover", over));
        let leave = self.with(|editor, event: web::DragEvent| {
            let into = event.related_target().map(|into| into.unchecked_into::<web::Node>());
            if !editor.content().contains(into.as_ref()) {
                editor.show_drop(None);
            }
        });
        listeners.push(Listener::new(&content, "dragleave", leave));
        listeners.push(Listener::new(&document, "dragend", self.with(|editor, _: web::Event| editor.show_drop(None))));
        listeners.push(Listener::new(&content, "drop", self.with(|editor, event: web::DragEvent| editor.drop(&event))));
    }

    fn place(&self, x: f64, y: f64) -> usize {
        self.page.borrow().place_at(x, y)
    }
    fn mouse_down(self: &Rc<Self>, event: &web::MouseEvent, drag: &Rc<RefCell<Option<Drag>>>) {
        let target = event.target().map(|target| target.unchecked_into::<web::Element>());
        let widget = target.and_then(|target| target.closest(&format!("[{SWATCH_FROM}], .cm-foldPlaceholder")).ok().flatten());
        if widget.is_some() {
            return event.prevent_default();
        }
        if event.button() != 0 {
            return;
        }
        let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
        let place = self.place(x, y);
        let clicks = event.detail().max(1);
        let clicks = (clicks - 1) % 3 + 1;
        let selection = self.selection();
        let inside = selection.ranges.iter().any(|range| range.from() <= place && place < range.to() && !range.is_empty());
        if inside && clicks == 1 && !event.shift_key() && !event.ctrl_key() && !event.alt_key() && self.is_on_selection(x, y) {
            // The browser may drag the text; without a drag the click puts the cursor there.
            let this = self.weak();
            let up = Listener::with(&self.content(), "mouseup", Listen { once: true, ..Listen::default() }, move |_: web::Event| {
                if let Some(editor) = this.upgrade() {
                    editor.select_without_scroll(Selection::cursor(place));
                }
            });
            // Kept as long as the button is held: a drag never comes to `mouseup`.
            let gone = Listener::with(&self.content(), "dragstart", Listen { once: true, ..Listen::default() }, {
                let drag = drag.clone();
                move |_: web::Event| {
                    let drag = drag.clone();
                    view::queue_microtask(move || drop(drag.take()));
                }
            });
            drag.replace(Some(Drag {
                start: Selected::at(place),
                clicks: 0,
                before: Vec::new(),
                corner: None,
                last: Cell::new((x, y)),
                _listeners: RefCell::new(vec![up, gone]),
                _scroll: Timer::after(0, || {}),
            }));
            return;
        }
        event.prevent_default();
        self.focus();
        self.completing.close(self);
        let start = if event.shift_key() {
            Selected { head: selection.main().anchor, anchor: selection.main().anchor }
        } else {
            unit_at(&self.buffer.borrow(), place, clicks)
        };
        let mut before = Vec::new();
        if event.ctrl_key() || event.meta_key() {
            // Once more on a cursor takes it away.
            let same = selection.ranges.iter().position(|range| *range == start || (range.is_empty() && range.head == place));
            before = selection.ranges.clone();
            if let Some(same) = same.filter(|_| before.len() > 1) {
                before.remove(same);
                let main = before.len() - 1;
                return self.select_without_scroll(Selection::of(before, main));
            }
        }
        let held = drag.clone();
        let moving = self.with(move |editor, event: web::MouseEvent| {
            if event.buttons() & 1 == 0 {
                drop(held.take());
                return;
            }
            if let Some(drag) = &*held.borrow() {
                drag.last.set((f64::from(event.client_x()), f64::from(event.client_y())));
                editor.drag_to(drag);
            }
        });
        let held = drag.clone();
        let up = move |_: web::Event| {
            let held = held.clone();
            view::queue_microtask(move || drop(held.take()));
        };
        let document = self.page.borrow().document.clone();
        // At the edge the text goes on by itself.
        let held = drag.clone();
        let this = self.weak();
        let scroll = Timer::every(50, move || {
            let (Some(editor), Some(drag)) = (this.upgrade(), &*held.borrow()) else { return };
            let view = Rect::of_element(&editor.scroller());
            let (x, y) = drag.last.get();
            let past = |at: f64, from: f64, to: f64| if at <= from + 6.0 { at - from - 6.0 } else { (at - to + 6.0).max(0.0) };
            let (aside, down) = (past(x, view.left, view.right), past(y, view.top, view.bottom));
            if aside != 0.0 || down != 0.0 {
                let scroller = editor.scroller();
                scroller.set_scroll_left(scroller.scroll_left() + aside as i32);
                scroller.set_scroll_top(scroller.scroll_top() + down as i32);
                editor.drag_to(drag);
            }
        });
        drag.replace(Some(Drag {
            start,
            clicks,
            before,
            corner: event.alt_key().then_some((x, y + f64::from(self.scroller().scroll_top()))),
            last: Cell::new((x, y)),
            _listeners: RefCell::new(vec![Listener::new(&document, "mousemove", moving), Listener::new(&document, "mouseup", up)]),
            _scroll: scroll,
        }));
        if let Some(drag) = &*drag.borrow() {
            self.drag_to(drag);
        }
    }
    fn is_on_selection(&self, x: f64, y: f64) -> bool {
        let page = self.page.borrow();
        let marks = page.root.query_selector_all(".cm-selectionBackground");
        marks.is_ok_and(|marks| (0..marks.length()).filter_map(|at| marks.get(at)).any(|mark| {
            let rect = Rect::of_element(mark.unchecked_ref());
            rect.left <= x && x <= rect.right && rect.top <= y && y <= rect.bottom
        }))
    }
    fn drag_to(&self, drag: &Drag) {
        let (x, y) = drag.last.get();
        let mut ranges = drag.before.clone();
        if let Some(corner) = drag.corner {
            ranges.extend(self.rectangle(corner, (x, y)));
        } else {
            let to = unit_at(&self.buffer.borrow(), self.place(x, y), drag.clicks);
            ranges.push(if to.from() < drag.start.from() {
                Selected { anchor: drag.start.to(), head: to.from() }
            } else {
                Selected { anchor: drag.start.from(), head: to.to().max(drag.start.to()) }
            });
        }
        let main = ranges.len().saturating_sub(1);
        if !ranges.is_empty() {
            self.select_without_scroll(Selection::of(ranges, main));
        }
    }
    /// One selection in each line between the two corners.
    fn rectangle(&self, corner: (f64, f64), to: (f64, f64)) -> Vec<Selected> {
        let corner = (corner.0, corner.1 - f64::from(self.scroller().scroll_top()));
        let (left, right, rightwards) = (corner.0.min(to.0), corner.0.max(to.0), corner.0 <= to.0);
        let (first, last) = (self.place(corner.0, corner.1), self.place(to.0, to.1));
        let (first, last) = (first.min(last), first.max(last));
        let starts: Vec<usize> = {
            let buffer = self.buffer.borrow();
            let start = buffer.line_start(first);
            let more = buffer.text[start..last].match_indices('\n').map(|(at, _)| start + at + 1);
            std::iter::once(start).chain(more).collect()
        };
        let page = self.page.borrow();
        starts.into_iter().map(|start| {
            let y = page.coords(start, true).middle();
            let (from, to) = (page.place_at(left, y), page.place_at(right, y));
            if rightwards { Selected { anchor: from, head: to } } else { Selected { anchor: to, head: from } }
        }).collect()
    }

    fn click(self: &Rc<Self>, event: &web::MouseEvent) {
        let Some(target) = event.target().map(|target| target.unchecked_into::<web::Element>()) else { return };
        if let Ok(Some(swatch)) = target.closest(&format!("[{SWATCH_FROM}]")) {
            event.prevent_default();
            return self.open_swatch(swatch.unchecked_into());
        }
        if let Ok(Some(folded)) = target.closest(".cm-foldPlaceholder") {
            event.prevent_default();
            let page = self.page.borrow();
            let place = page.place_of(&folded, 0);
            drop(page);
            let fold = place.and_then(|place| self.folds.borrow().iter().position(|fold| fold.start == place));
            if let Some(fold) = fold {
                self.folds.borrow_mut().remove(fold);
                self.refresh_marks();
            }
        }
    }
    fn press_gutter(self: &Rc<Self>, event: &web::MouseEvent) {
        event.prevent_default();
        let target = event.target().map(|target| target.unchecked_into::<web::Element>());
        if target.is_some_and(|target| target.closest(".cm-foldGutter").ok().flatten().is_some()) {
            let place = self.place(f64::from(event.client_x()), f64::from(event.client_y()));
            self.toggle_fold(place);
        }
    }

    pub(super) fn selected_text(&self) -> String {
        let buffer = self.buffer.borrow();
        let parts = buffer.selection.ranges.iter().filter(|range| !range.is_empty());
        let parts: Vec<&str> = parts.map(|range| &buffer.text[range.from()..range.to()]).collect();
        parts.join("\n")
    }

    fn show_drop(&self, at: Option<(f64, f64)>) {
        let shown = self.root().query_selector(".cm-dropCursor").ok().flatten();
        let Some((x, y)) = at.filter(|_| !self.is_read_only()) else {
            if let Some(shown) = shown {
                shown.remove();
            }
            return;
        };
        let shown = shown.map(|shown| shown.unchecked_into()).unwrap_or_else(|| {
            let mark = self.make("div", "cm-dropCursor");
            let _ = self.scroller().append_child(&mark);
            mark
        });
        let page = self.page.borrow();
        let rect = page.coords(page.place_at(x, y), true);
        let view = Rect::of_element(&page.scroller);
        style(&shown, "left", &format!("{}px", rect.left - view.left + f64::from(page.scroller.scroll_left())));
        style(&shown, "top", &format!("{}px", rect.top - view.top + f64::from(page.scroller.scroll_top())));
        style(&shown, "height", &format!("{}px", rect.bottom - rect.top));
    }
    fn drop(self: &Rc<Self>, event: &web::DragEvent) {
        event.prevent_default();
        self.show_drop(None);
        let text = event.data_transfer().and_then(|data| data.get_data("Text").ok()).filter(|text| !text.is_empty());
        let Some(text) = text else { return };
        let text = text.replace("\r\n", "\n");
        let place = self.place(f64::from(event.client_x()), f64::from(event.client_y()));
        let selection = self.selection();
        let from_here = !selection.main().is_empty() && self.selected_text() == text && !event.ctrl_key();
        let mut changes = Vec::new();
        if from_here {
            if selection.ranges.iter().any(|range| range.from() <= place && place <= range.to()) {
                return self.select(Selection::cursor(place));
            }
            changes.extend(selection.ranges.iter().filter(|range| !range.is_empty()).map(|range| Change::new(range.from(), range.to(), "")));
        }
        changes.push(Change::new(place, place, text.as_str()));
        changes.sort_by_key(|change| change.from);
        let start = mapped(&changes, place, false);
        let selection = Some(Selection::one(start, start + text.len()));
        self.apply(Edit { changes, selection, kind: Kind::Other }, After { immediate: true, ..After::default() });
        self.focus();
    }
}
