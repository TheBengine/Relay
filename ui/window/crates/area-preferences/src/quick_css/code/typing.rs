// SPDX-License-Identifier: AGPL-3.0-or-later

//! What is typed, pasted, cut, and written with an input method.

use super::buffer::{Change, Kind, Selection};
use super::commands::{self, Edit, Reach};
use super::view::{After, Editor};
use std::rc::Rc;
use view::prelude::*;
use view::web;

impl Editor {
    pub(super) fn listen_to_typing(self: &Rc<Self>) {
        let content = self.content();
        let document = self.page.borrow().document.clone();
        let mut listeners = Vec::new();
        listeners.push(Listener::new(&content, "beforeinput", self.with(|editor, event: web::InputEvent| editor.before_input(&event))));
        listeners.push(Listener::new(&content, "compositionstart", self.with(|editor, _: web::Event| {
            // The text field of the browser takes over in the line; what is selected goes first.
            if !editor.selection().main().is_empty() {
                let edit = commands::insert(&editor.buffer.borrow(), "", Kind::Typed);
                editor.apply(edit, After::default());
            }
            editor.composing.set(true);
        })));
        listeners.push(Listener::new(&content, "compositionend", self.with(|editor, _: web::Event| {
            let this = editor.weak();
            view::queue_microtask(move || {
                if let Some(editor) = this.upgrade() {
                    editor.read_composed();
                }
            });
        })));
        listeners.push(Listener::new(&content, "paste", self.with(|editor, event: web::ClipboardEvent| {
            event.prevent_default();
            let text = event.clipboard_data().and_then(|data| data.get_data("text/plain").ok()).unwrap_or_default();
            if text.is_empty() {
                return;
            }
            let edit = commands::paste(&editor.buffer.borrow(), &text.replace("\r\n", "\n").replace('\r', "\n"));
            editor.apply(edit, After { immediate: true, ..After::default() });
        })));
        for kind in ["copy", "cut"] {
            listeners.push(Listener::new(&content, kind, self.with(move |editor, event: web::ClipboardEvent| {
                event.prevent_default();
                let whole_lines = editor.selection().ranges.iter().all(|range| range.is_empty());
                let text = if whole_lines {
                    let buffer = editor.buffer.borrow();
                    let lines: Vec<&str> = buffer.selection.ranges.iter().map(|range| buffer.line(range.head)).collect();
                    lines.join("\n") + "\n"
                } else {
                    editor.selected_text()
                };
                if let Some(data) = event.clipboard_data() {
                    let _ = data.set_data("text/plain", &text);
                }
                if kind == "cut" {
                    let edit = {
                        let buffer = editor.buffer.borrow();
                        if whole_lines { commands::delete_lines(&buffer) } else { commands::insert(&buffer, "", Kind::Other) }
                    };
                    editor.apply(edit, After::default());
                }
            })));
        }
        for (kind, focused) in [("focus", true), ("blur", false)] {
            listeners.push(Listener::new(&content, kind, self.with(move |editor, _: web::Event| {
                let _ = editor.root().class_list().toggle_with_force("cm-focused", focused);
                if !focused {
                    editor.completing.focus_lost(editor);
                }
            })));
        }
        listeners.push(Listener::new(&document, "selectionchange", self.with(|editor, _: web::Event| editor.read_native_selection())));
        self.listeners.borrow_mut().extend(listeners);
    }

    fn before_input(self: &Rc<Self>, event: &web::InputEvent) {
        let kind = event.input_type();
        if self.composing.get() || kind == "insertCompositionText" || kind == "deleteCompositionText" {
            return;
        }
        event.prevent_default();
        let delete = |forward, by| {
            let edit = commands::delete(&self.buffer.borrow(), forward, by, &self.indent());
            if let Some(edit) = edit {
                self.apply(edit, After::default());
            }
        };
        match &*kind {
            "insertText" | "insertReplacementText" | "insertFromYank" => {
                let Some(text) = event.data() else { return };
                self.type_text(&text);
            }
            "insertLineBreak" | "insertParagraph" => {
                let edit = commands::new_line(&self.buffer.borrow(), &self.tree(), &self.indent());
                self.apply(edit, After::default());
            }
            "deleteContentBackward" => delete(false, Reach::Letter),
            "deleteContentForward" => delete(true, Reach::Letter),
            "deleteWordBackward" => delete(false, Reach::Word),
            "deleteWordForward" => delete(true, Reach::Word),
            "deleteSoftLineBackward" | "deleteHardLineBackward" => delete(false, Reach::Line),
            "deleteSoftLineForward" | "deleteHardLineForward" => delete(true, Reach::Line),
            "historyUndo" => self.step(true),
            "historyRedo" => self.step(false),
            _ => {}
        }
    }
    pub(super) fn type_text(self: &Rc<Self>, text: &str) {
        let edit = commands::type_text(&self.buffer.borrow(), &self.tree(), text);
        self.completing.expect_typing();
        self.apply(edit, After::default());
        self.completing.typed(self, text);
    }

    /// The line as the input method has left it.
    fn read_composed(self: &Rc<Self>) {
        self.composing.set(false);
        let head = self.selection().main().head;
        let Some((line, written)) = self.page.borrow().written_line(head) else { return };
        let old = self.buffer.borrow().text[line.from..line.to].to_owned();
        let written = written.replace('\u{a0}', " ");
        let same = |one: char, other: char| one == other;
        let start: usize = old.chars().zip(written.chars()).take_while(|(one, other)| same(*one, *other)).map(|(c, _)| c.len_utf8()).sum();
        let start = start.min(head - line.from);
        let ends = old[start..].chars().rev().zip(written[start..].chars().rev());
        let end: usize = ends.take_while(|(one, other)| same(*one, *other)).map(|(c, _)| c.len_utf8()).sum();
        self.page.borrow_mut().forget_line(head);
        let insert = &written[start..written.len() - end];
        // A line with something folded up in it cannot be read back.
        if (start == old.len() - end && insert.is_empty()) || self.folds.borrow().iter().any(|fold| line.from <= fold.start && fold.start <= line.to) {
            return self.refresh_marks();
        }
        let change = Change::new(line.from + start, line.from + old.len() - end, insert);
        let selection = Some(Selection::cursor(line.from + start + insert.len()));
        let typed = insert.to_owned();
        self.completing.expect_typing();
        self.apply(Edit { changes: vec![change], selection, kind: Kind::Typed }, After::default());
        self.completing.typed(self, &typed);
    }

    /// Where a screen reader or the browser's menu has put the cursor.
    fn read_native_selection(&self) {
        if self.composing.get() || !self.has_focus() {
            return;
        }
        let window = self.page.borrow().document.default_view();
        let Some(native) = window.and_then(|window| window.get_selection().ok().flatten()) else { return };
        let (Some(anchor), Some(head)) = (native.anchor_node(), native.focus_node()) else { return };
        let page = self.page.borrow();
        let places = page.place_of(&anchor, native.anchor_offset() as usize).zip(page.place_of(&head, native.focus_offset() as usize));
        drop(page);
        let Some((anchor, head)) = places else { return };
        let main = self.selection().main();
        if (main.anchor, main.head) != (anchor, head) {
            self.select_without_scroll(Selection::one(anchor, head));
        }
    }
}
