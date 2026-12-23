// SPDX-License-Identifier: AGPL-3.0-or-later

//! The code field: what CodeMirror's `EditorView` is to the present window. The text and what is
//! known of it stand in here, `page` draws it; keys, the mouse and typing are in files of their own.

use super::buffer::{mapped, utf16, Buffer, Change, Kind, Selected, Selection};
use super::commands::{matching_bracket, Edit, Indent};
use super::completion_popup::Completing;
use super::lines::{foldable, lines, Mark, Swatch};
use super::lint::{lint, Problem, Severity};
use super::page::{attribute, element, style, text_element, Page};
use super::panels::Panels;
use super::phrases::{phrase, Phrase};
use super::search::Query;
use super::swatches::swatches;
use super::tooltips::Tooltips;
use super::tree::Tree;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::{Rc, Weak};
use view::prelude::*;

const LINT_DELAY_MS: i32 = 300;

#[derive(Clone, PartialEq, Debug)]
pub struct Options {
    pub label: Str,
    pub placeholder: Str,
    pub read_only: bool,
    pub tab_size: usize,
    pub with_tabs: bool,
    pub wrap: bool,
    pub line_numbers: bool,
    pub complete_while_typing: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Status {
    pub line: usize,
    pub column: usize,
    pub selected: usize,
    pub lines: usize,
    pub characters: usize,
    pub errors: usize,
    pub warnings: usize,
    /// Another one for each text.
    pub revision: u32,
}
impl Default for Status {
    fn default() -> Self {
        Self { line: 1, column: 1, selected: 0, lines: 1, characters: 0, errors: 0, warnings: 0, revision: 0 }
    }
}

/// What the keys do that is not about the text alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Save,
    Format,
    Outline,
    PickElement,
}

pub struct Hooks {
    /// The new text, and whether it is to be stored at once.
    pub changed: Box<dyn Fn(&str, bool)>,
    pub status: Box<dyn Fn(Status)>,
    pub command: Box<dyn Fn(Command)>,
    pub pick_color: Box<dyn Fn(Range<usize>, HtmlElement)>,
    pub open_variable: Box<dyn Fn(&str)>,
}

pub struct Editor {
    this: Weak<Editor>,
    pub(super) page: RefCell<Page>,
    pub(super) buffer: RefCell<Buffer>,
    pub(super) tree: RefCell<Rc<Tree>>,
    pub(super) swatches: RefCell<Rc<Vec<Swatch>>>,
    pub(super) folds: RefCell<Vec<Range<usize>>>,
    pub(super) problems: RefCell<Vec<Rc<Problem>>>,
    pub(super) query: RefCell<Query>,
    pub(super) panels: Panels,
    pub(super) tooltips: Tooltips,
    pub(super) completing: Completing,
    pub(super) options: RefCell<Options>,
    pub(super) hooks: Hooks,
    /// Where up and down go along.
    pub(super) goal: Cell<Option<f64>>,
    pub(super) composing: Cell<bool>,
    /// Tab goes to the next field instead of indenting.
    pub(super) tab_leaves: Cell<bool>,
    revision: Cell<u32>,
    pub(super) listeners: RefCell<Vec<Listener>>,
    resize: RefCell<Option<ResizeWatch>>,
    lint_timer: RefCell<Option<Timer>>,
    announce_timer: RefCell<Option<Timer>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct After {
    /// To be stored at once.
    pub immediate: bool,
    /// Not written here, so nobody is told.
    pub remote: bool,
    pub keep_view: bool,
}

impl Editor {
    pub fn new(parent: &HtmlElement, buffer: Buffer, options: Options, hooks: Hooks) -> Rc<Self> {
        let page = Page::new(parent);
        let editor = Rc::new_cyclic(|this: &Weak<Editor>| Self {
            this: this.clone(),
            panels: Panels::default(),
            tooltips: Tooltips::default(),
            completing: Completing::default(),
            page: RefCell::new(page),
            buffer: RefCell::new(buffer),
            tree: RefCell::default(),
            swatches: RefCell::default(),
            folds: RefCell::default(),
            problems: RefCell::default(),
            query: RefCell::default(),
            options: RefCell::new(options.clone()),
            hooks,
            goal: Cell::new(None),
            composing: Cell::new(false),
            tab_leaves: Cell::new(false),
            revision: Cell::new(0),
            listeners: RefCell::default(),
            resize: RefCell::default(),
            lint_timer: RefCell::default(),
            announce_timer: RefCell::default(),
        });
        editor.read_text();
        editor.apply_options(&options);
        editor.redraw(false);
        editor.listen_to_keys();
        editor.listen_to_mouse();
        editor.listen_to_hover();
        editor.listen_to_typing();
        let seen = editor.this.clone();
        let watch = ResizeWatch::new(&[&editor.content(), &editor.scroller()], move |_| {
            if let Some(editor) = seen.upgrade() {
                editor.measure(false);
            }
        });
        editor.resize.replace(Some(watch));
        editor.lint_soon();
        editor
    }
    pub fn close(&self) {
        self.tooltips.clear();
        self.listeners.take();
        self.resize.take();
        self.lint_timer.take();
        self.announce_timer.take();
        self.page.borrow().root.remove();
    }
    pub(super) fn weak(&self) -> Weak<Self> {
        self.this.clone()
    }
    /// `run` with the editor, for listeners that must not keep it.
    pub(super) fn with<A>(&self, run: impl Fn(&Rc<Editor>, A) + 'static) -> impl Fn(A) + 'static {
        let this = self.this.clone();
        move |value| {
            if let Some(editor) = this.upgrade() {
                run(&editor, value);
            }
        }
    }

    pub fn content(&self) -> HtmlElement {
        self.page.borrow().content.clone()
    }
    pub fn scroller(&self) -> HtmlElement {
        self.page.borrow().scroller.clone()
    }
    pub fn root(&self) -> HtmlElement {
        self.page.borrow().root.clone()
    }
    pub fn text(&self) -> String {
        self.buffer.borrow().text.clone()
    }
    pub fn tree(&self) -> Rc<Tree> {
        self.tree.borrow().clone()
    }
    pub fn selection(&self) -> Selection {
        self.buffer.borrow().selection.clone()
    }
    pub fn to_json(&self) -> Value {
        self.buffer.borrow().to_json()
    }
    pub fn problems(&self) -> Vec<Rc<Problem>> {
        self.problems.borrow().clone()
    }
    pub fn is_read_only(&self) -> bool {
        self.options.borrow().read_only
    }
    pub(super) fn indent(&self) -> Indent {
        let options = self.options.borrow();
        Indent { tab_size: options.tab_size, with_tabs: options.with_tabs }
    }

    pub fn focus(&self) {
        let options = view::web::FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = self.content().focus_with_options(&options);
        self.page.borrow().show_native_selection(self.selection().main());
    }
    pub fn has_focus(&self) -> bool {
        let content = self.content();
        let document = content.owner_document();
        document.is_some_and(|document| document.active_element().as_ref() == Some(content.unchecked_ref()))
    }

    pub fn set_options(&self, options: Options) {
        if *self.options.borrow() != options {
            self.options.replace(options.clone());
            self.apply_options(&options);
            self.redraw(false);
        }
    }
    fn apply_options(&self, options: &Options) {
        let page = self.page.borrow();
        attribute(&page.content, "aria-label", &options.label);
        attribute(&page.content, "aria-placeholder", &options.placeholder);
        if options.read_only {
            attribute(&page.content, "aria-readonly", "true");
        } else {
            let _ = page.content.remove_attribute("aria-readonly");
        }
        style(&page.content, "tab-size", &options.tab_size.to_string());
        let _ = page.content.class_list().toggle_with_force("cm-lineWrapping", options.wrap);
        page.show_numbers(options.line_numbers);
    }

    // Changing

    pub fn apply(&self, edit: Edit, after: After) {
        if edit.changes.is_empty() {
            if let Some(selection) = edit.selection {
                self.select(selection);
            }
            return;
        }
        if self.is_read_only() {
            return;
        }
        self.buffer.borrow_mut().change(&edit.changes, edit.selection, edit.kind, js_sys::Date::now());
        self.changed(&edit.changes, after);
    }
    /// Another text, put there by something else.
    pub fn set_text_from_outside(&self, text: &str) {
        let length = self.buffer.borrow().text.len();
        self.buffer.borrow_mut().change_from_outside(text);
        self.changed(&[Change::new(0, length, text)], After { remote: true, keep_view: true, ..After::default() });
    }
    pub fn insert(&self, text: &str) {
        let edit = super::commands::insert(&self.buffer.borrow(), text, Kind::Other);
        self.apply(edit, After::default());
    }
    pub fn step(&self, back: bool) {
        if self.is_read_only() {
            return;
        }
        let changes = if back { self.buffer.borrow_mut().undo() } else { self.buffer.borrow_mut().redo() };
        if let Some(changes) = changes {
            self.changed(&changes, After { immediate: true, ..After::default() });
        }
    }

    fn read_text(&self) {
        let tree = Rc::new(Tree::parse(&self.buffer.borrow().text));
        self.swatches.replace(Rc::new(swatches(&self.buffer.borrow().text, &tree)));
        self.tree.replace(tree);
    }
    fn changed(&self, changes: &[Change], after: After) {
        self.goal.set(None);
        self.read_text();
        self.folds.borrow_mut().retain_mut(|fold| {
            let touched = changes.iter().any(|change| change.from < fold.end && fold.start < change.to);
            *fold = mapped(changes, fold.start, true)..mapped(changes, fold.end, false);
            !touched && fold.start < fold.end
        });
        for problem in self.problems.borrow_mut().iter_mut() {
            let moved = mapped(changes, problem.from, true)..mapped(changes, problem.to, false);
            if moved != (problem.from..problem.to) {
                *problem = Rc::new(Problem { from: moved.start, to: moved.end.max(moved.start), ..(**problem).clone() });
            }
        }
        self.problems.borrow_mut().retain(|problem| problem.from < problem.to);
        self.completing.text_changed(changes);
        self.revision.set(self.revision.get() + 1);
        self.unfold_at_cursors();
        self.tooltips.clear();
        self.redraw(true);
        if !after.keep_view {
            self.show_cursor();
        }
        if !after.remote {
            let text = self.text();
            (self.hooks.changed)(&text, after.immediate);
        }
        self.panels.problems_changed(self);
        self.lint_soon();
    }

    pub fn select(&self, selection: Selection) {
        self.goal.set(None);
        self.select_without_scroll(selection);
        self.show_cursor();
    }
    pub(super) fn select_without_scroll(&self, selection: Selection) {
        if self.selection() == selection {
            return;
        }
        self.buffer.borrow_mut().select(selection);
        self.unfold_at_cursors();
        self.tooltips.clear_at_cursor();
        self.redraw(true);
        self.completing.selection_changed(self);
        self.panels.problems_changed(self);
    }
    /// Goes to the place and shows it in the middle.
    pub fn go_to(&self, from: usize, to: usize) {
        let length = self.buffer.borrow().text.len();
        self.select_without_scroll(Selection::one(from.min(length), to.min(length)));
        self.page.borrow().scroll_into_view(from.min(length), true);
    }
    /// As `go_to`, no further than needed.
    pub fn go_near(&self, from: usize) {
        self.select_without_scroll(Selection::cursor(from.min(self.buffer.borrow().text.len())));
        self.show_cursor();
    }
    pub(super) fn show_cursor(&self) {
        let head = self.selection().main().head;
        self.page.borrow().scroll_into_view(head, false);
    }

    // Drawing

    fn marks(&self) -> Vec<Mark> {
        let buffer = self.buffer.borrow();
        let mut marks = Vec::new();
        for problem in self.problems.borrow().iter() {
            let class = match problem.severity {
                Severity::Error => "cm-lintRange cm-lintRange-error",
                Severity::Warning => "cm-lintRange cm-lintRange-warning",
            };
            marks.push(Mark { at: problem.from..problem.to, class });
        }
        if self.has_focus() || self.panels.is_searching() {
            self.search_marks(&buffer, &mut marks);
        }
        if self.is_marking_brackets() {
            let tree = self.tree.borrow();
            for range in buffer.selection.ranges.iter().filter(|range| range.is_empty()) {
                if let Some((at, other)) = matching_bracket(&buffer, &tree, range.head) {
                    let class = if other.is_some() { "cm-matchingBracket" } else { "cm-nonmatchingBracket" };
                    marks.extend([Some(at), other].into_iter().flatten().map(|at| Mark { at: at..at + 1, class }));
                }
            }
        }
        marks.extend(self.completing.fields().into_iter().map(|at| Mark { at, class: "cm-snippetField" }));
        marks
    }
    fn is_marking_brackets(&self) -> bool {
        self.revision.get() > 0 || self.selection() != Selection::cursor(0)
    }
    pub(super) fn redraw(&self, moved: bool) {
        if self.composing.get() {
            return;
        }
        let marks = self.marks();
        {
            let buffer = self.buffer.borrow();
            let tree = self.tree.borrow();
            let folds = self.folds.borrow();
            let lines = lines(&buffer.text, &tree, &folds, &marks, &self.swatches.borrow());
            let foldable: Vec<Option<bool>> = lines.iter().map(|line| {
                let folded = folds.iter().any(|fold| line.from <= fold.start && fold.start <= line.to);
                if folded { Some(true) } else { foldable(&buffer.text, &tree, line.from).map(|_| false) }
            }).collect();
            let options = self.options.borrow();
            let placeholder = buffer.text.is_empty().then_some(&*options.placeholder);
            let mut page = self.page.borrow_mut();
            page.draw(lines, &foldable, placeholder);
            page.show_active(&buffer.selection, options.line_numbers);
        }
        self.measure(moved);
        if self.has_focus() {
            self.page.borrow().show_native_selection(self.selection().main());
        }
        (self.hooks.status)(self.status());
    }
    fn measure(&self, moved: bool) {
        // Nothing has a size while the tab is not shown.
        if self.root().offset_height() == 0 {
            return;
        }
        self.page.borrow_mut().measure();
        self.page.borrow().draw_selection(&self.selection(), moved);
        self.tooltips.place(self);
        self.completing.place(self);
    }
    pub(super) fn refresh_marks(&self) {
        self.redraw(false);
    }

    pub fn status(&self) -> Status {
        let buffer = self.buffer.borrow();
        let head = buffer.selection.main().head;
        let problems = self.problems.borrow();
        let count = |severity| problems.iter().filter(|problem| problem.severity == severity).count();
        Status {
            line: buffer.text[..head].matches('\n').count() + 1,
            column: utf16(&buffer.text[buffer.line_start(head)..head]) + 1,
            selected: buffer.selection.ranges.iter().map(|range| utf16(&buffer.text[range.from()..range.to()])).sum(),
            lines: buffer.text.matches('\n').count() + 1,
            characters: utf16(&buffer.text),
            errors: count(Severity::Error),
            warnings: count(Severity::Warning),
            revision: self.revision.get(),
        }
    }

    // Folding

    fn unfold_at_cursors(&self) {
        let selection = self.selection();
        let inside = |fold: &Range<usize>| selection.ranges.iter().any(|range| fold.start < range.head && range.head < fold.end);
        self.folds.borrow_mut().retain(|fold| !inside(fold));
    }
    fn announce_fold(&self, fold: &Range<usize>, folded: bool) {
        let buffer = self.buffer.borrow();
        let number = |place: usize| buffer.text[..place].matches('\n').count() + 1;
        let what = phrase(if folded { Phrase::FoldedLines } else { Phrase::UnfoldedLines });
        self.announce(&format!("{what} {} {} {}.", number(fold.start), phrase(Phrase::To), number(fold.end)));
    }
    fn set_fold(&self, fold: Range<usize>, folded: bool) {
        {
            let mut folds = self.folds.borrow_mut();
            folds.retain(|other| if folded { other.start < fold.start || other.end > fold.end } else { *other != fold });
            if folded && !folds.iter().any(|other| other.start <= fold.start && fold.end <= other.end) {
                folds.push(fold.clone());
                folds.sort_by_key(|fold| fold.start);
            }
        }
        self.announce_fold(&fold, folded);
        if folded {
            // A cursor in what is hidden goes before it.
            let mut buffer = self.buffer.borrow_mut();
            let out = |place: usize| if fold.start < place && place < fold.end { fold.start } else { place };
            let ranges = buffer.selection.ranges.iter().map(|range| Selected { anchor: out(range.anchor), head: out(range.head) });
            let selection = Selection::of(ranges.collect(), buffer.selection.main);
            buffer.select(selection);
        }
        self.redraw(false);
    }
    /// Of the line that is drawn there: folds it up, or shows it again.
    pub(super) fn toggle_fold(&self, place: usize) {
        let line = self.page.borrow().line_at(place).clone();
        let folded = self.folds.borrow().iter().find(|fold| line.from <= fold.start && fold.start <= line.to).cloned();
        match folded {
            Some(fold) => self.set_fold(fold, false),
            None => {
                self.fold(line.from);
            }
        }
    }
    fn fold(&self, start: usize) -> bool {
        let fold = foldable(&self.buffer.borrow().text, &self.tree(), start);
        fold.map(|fold| self.set_fold(fold, true)).is_some()
    }
    /// The block that the cursor is in, from its first line.
    pub(super) fn fold_at_cursor(&self) {
        let head = self.selection().main().head;
        let starts: Vec<usize> = {
            let buffer = self.buffer.borrow();
            let before = buffer.line_start(head);
            std::iter::once(before).chain(buffer.text[..before].rmatch_indices('\n').skip(1).map(|(at, _)| at + 1)).chain([0]).collect()
        };
        let tree = self.tree();
        let holds = |start: &usize| {
            let fold = foldable(&self.buffer.borrow().text, &tree, *start);
            fold.is_some_and(|fold| self.buffer.borrow().line_start(head) == *start || head <= fold.end)
        };
        if let Some(start) = starts.into_iter().find(holds) {
            self.fold(start);
        }
    }
    pub(super) fn unfold_at_cursor(&self) {
        let head = self.selection().main().head;
        let line = self.page.borrow().line_at(head).clone();
        let fold = self.folds.borrow().iter().find(|fold| line.from <= fold.start && fold.start <= line.to).cloned();
        if let Some(fold) = fold {
            self.set_fold(fold, false);
        }
    }
    pub(super) fn fold_all(&self, folded: bool) {
        if !folded {
            self.folds.take();
            return self.redraw(false);
        }
        let mut folds: Vec<Range<usize>> = Vec::new();
        {
            let (buffer, tree) = (self.buffer.borrow(), self.tree.borrow());
            let mut start = 0;
            while start <= buffer.text.len() {
                let fold = foldable(&buffer.text, &tree, start);
                let from = fold.as_ref().map_or(start, |fold| fold.end);
                folds.extend(fold);
                start = buffer.line_end(from) + 1;
            }
        }
        for fold in folds {
            self.set_fold(fold, true);
        }
    }

    pub fn open_search(&self) {
        self.panels.open_search(self);
    }
    pub fn open_go_to_line(&self) {
        self.panels.open_go_to_line(self);
    }
    pub fn open_problems(&self) {
        self.panels.open_problems(self);
    }

    // Problems

    pub fn lint_soon(&self) {
        let this = self.this.clone();
        self.lint_timer.replace(Some(Timer::after(LINT_DELAY_MS, move || {
            if let Some(editor) = this.upgrade() {
                editor.lint_now();
            }
        })));
    }
    fn lint_now(&self) {
        let problems = lint(&self.buffer.borrow().text, &self.tree.borrow());
        let same = |one: &[Rc<Problem>]| one.len() == problems.len() && one.iter().zip(&problems).all(|(one, other)| **one == *other);
        if same(&self.problems.borrow()) {
            return;
        }
        self.problems.replace(problems.into_iter().map(Rc::new).collect());
        self.redraw(false);
        self.panels.problems_changed(self);
    }

    /// For screen readers.
    pub(super) fn announce(&self, text: &str) {
        let page = self.page.borrow();
        page.announced.set_text_content(None);
        let _ = page.announced.append_child(&text_element(&page.document, "div", "", text));
        let announced = page.announced.clone();
        self.announce_timer.replace(Some(Timer::after(200, move || announced.set_text_content(Some("\u{a0}")))));
    }
    pub(super) fn make(&self, tag: &str, class: &str) -> HtmlElement {
        element(&self.page.borrow().document, tag, class)
    }
    pub(super) fn make_text(&self, tag: &str, class: &str, text: &str) -> HtmlElement {
        text_element(&self.page.borrow().document, tag, class, text)
    }
}
