// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rows under the text: search and replace, going to a line, the list of problems. With the
//! elements of CodeMirror's panels.

use super::buffer::Selection;
use super::lint::Problem;
use super::page::attribute;
use super::phrases::{phrase, Phrase};
use super::search::Query;
use super::view::Editor;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{self, HtmlInputElement};

struct SearchPanel {
    dom: HtmlElement,
    search: HtmlInputElement,
    _listeners: Vec<Listener>,
}
struct LinePanel {
    dom: HtmlElement,
    field: HtmlInputElement,
    _listeners: Vec<Listener>,
}
struct ProblemPanel {
    dom: HtmlElement,
    list: HtmlElement,
    rows: Vec<(Option<Rc<Problem>>, HtmlElement)>,
    selected: Option<Rc<Problem>>,
    _listeners: Vec<Listener>,
}

#[derive(Default)]
pub struct Panels {
    holder: RefCell<Option<HtmlElement>>,
    search: RefCell<Option<SearchPanel>>,
    line: RefCell<Option<LinePanel>>,
    problems: RefCell<Option<ProblemPanel>>,
}

fn checked(input: &HtmlInputElement) -> bool {
    input.checked()
}

impl Panels {
    fn put(&self, editor: &Editor, panel: &HtmlElement) {
        let holder = self.holder.borrow_mut().get_or_insert_with(|| {
            let holder = editor.make("div", "cm-panels cm-panels-bottom");
            let _ = holder.set_attribute("style", "bottom: 0px;");
            let _ = editor.root().append_child(&holder);
            holder
        }).clone();
        let _ = panel.class_list().add_1("cm-panel");
        let _ = holder.append_child(panel);
    }
    fn take_away(&self, panel: &HtmlElement) {
        panel.remove();
        let empty = self.holder.borrow().as_ref().is_some_and(|holder| holder.child_element_count() == 0);
        if let Some(holder) = self.holder.borrow_mut().take_if(|_| empty) {
            holder.remove();
        }
    }
    pub fn is_searching(&self) -> bool {
        self.search.borrow().is_some()
    }
    /// So that Enter goes on to the next one, when the field has the focus.
    pub fn select_search_field(&self) {
        if let Some(panel) = &*self.search.borrow() {
            let document = panel.search.owner_document();
            if document.is_some_and(|document| document.active_element().as_ref() == Some(panel.search.unchecked_ref())) {
                panel.search.select();
            }
        }
    }

    pub fn open_search(&self, editor: &Editor) {
        if let Some(first) = editor.first_search() {
            let query = Query { search: first, ..editor.query.borrow().clone() };
            if let Some(panel) = &*self.search.borrow() {
                panel.search.set_value(&query.search);
            }
            editor.query.replace(query);
        }
        if let Some(panel) = &*self.search.borrow() {
            let _ = panel.search.focus();
            panel.search.select();
            return editor.refresh_marks();
        }
        let query = editor.query.borrow().clone();
        let field = |phrase_of: Phrase, name: &str, value: &str| {
            let input: HtmlInputElement = editor.make("input", "cm-textfield").unchecked_into();
            input.set_value(value);
            for (name, value) in [("placeholder", &*phrase(phrase_of)), ("aria-label", &*phrase(phrase_of)), ("name", name), ("form", "")] {
                attribute(&input, name, value);
            }
            input
        };
        let search = field(Phrase::Find, "search", &query.search);
        attribute(&search, "main-field", "true");
        let replace = field(Phrase::Replace, "replace", &query.replace);
        let check = |name: &str, on: bool| {
            let input: HtmlInputElement = editor.make("input", "").unchecked_into();
            for (name, value) in [("type", "checkbox"), ("name", name), ("form", "")] {
                attribute(&input, name, value);
            }
            input.set_checked(on);
            input
        };
        let checks = [
            (check("case", query.case_sensitive), Phrase::MatchCase),
            (check("re", query.regexp), Phrase::Regexp),
            (check("word", query.whole_word), Phrase::ByWord),
        ];
        let mut listeners = Vec::new();
        let commit = {
            let (search, replace, checks) = (search.clone(), replace.clone(), checks.each_ref().map(|(input, _)| input.clone()));
            Rc::new(editor.with(move |editor, _: web::Event| {
                editor.set_query(Query {
                    search: search.value(),
                    replace: replace.value(),
                    case_sensitive: checked(&checks[0]),
                    regexp: checked(&checks[1]),
                    whole_word: checked(&checks[2]),
                });
            }))
        };
        for input in [&search, &replace] {
            for kind in ["change", "keyup"] {
                let commit = commit.clone();
                listeners.push(Listener::new(input, kind, move |event: web::Event| commit(event)));
            }
        }
        for (input, _) in &checks {
            let commit = commit.clone();
            listeners.push(Listener::new(input, "change", move |event: web::Event| commit(event)));
        }
        let dom = editor.make("div", "cm-search");
        let mut button = |name: &str, text: Phrase, run: fn(&Editor)| {
            let button = editor.make_text("button", "cm-button", &phrase(text));
            attribute(&button, "name", name);
            attribute(&button, "type", "button");
            listeners.push(Listener::new(&button, "click", editor.with(move |editor, _: web::Event| run(editor))));
            let _ = dom.append_child(&button);
        };
        let _ = dom.append_child(&search);
        button("next", Phrase::Next, |editor| editor.find(true));
        button("prev", Phrase::Previous, |editor| editor.find(false));
        button("select", Phrase::All, Editor::select_matches);
        for (input, text) in &checks {
            let label = editor.make("label", "");
            let _ = label.append_child(input);
            let _ = label.append_with_str_1(&phrase(*text));
            let _ = dom.append_child(&label);
        }
        if !editor.is_read_only() {
            let _ = dom.append_child(&editor.make("br", ""));
            let _ = dom.append_child(&replace);
            button("replace", Phrase::Replace, Editor::replace_next);
            button("replaceAll", Phrase::ReplaceAll, Editor::replace_all);
        }
        let close = editor.make_text("button", "", "×");
        for (name, value) in [("name", "close"), ("aria-label", &*phrase(Phrase::Close)), ("type", "button")] {
            attribute(&close, name, value);
        }
        listeners.push(Listener::new(&close, "click", editor.with(|editor, _: web::Event| {
            editor.panels.close_search(editor);
        })));
        let _ = dom.append_child(&close);
        let (in_search, in_replace) = (search.clone(), replace);
        listeners.push(Listener::new(&dom, "keydown", editor.with(move |editor, event: web::KeyboardEvent| {
            let target = event.target();
            let is = |input: &HtmlInputElement| target.as_ref() == Some(input.unchecked_ref());
            let ctrl = event.ctrl_key() || event.meta_key();
            match &*event.key() {
                "Escape" => {
                    editor.panels.close_search(editor);
                }
                "F3" => editor.find(!event.shift_key()),
                "g" | "G" if ctrl => editor.find(!event.shift_key()),
                "f" if ctrl => editor.panels.open_search(editor),
                "Enter" if is(&in_search) => editor.find(!event.shift_key()),
                "Enter" if is(&in_replace) => editor.replace_next(),
                _ => return,
            }
            event.prevent_default();
        })));
        self.put(editor, &dom);
        search.select();
        let _ = search.focus();
        self.search.replace(Some(SearchPanel { dom, search, _listeners: listeners }));
        editor.refresh_marks();
    }
    /// Whether it was open.
    pub fn close_search(&self, editor: &Editor) -> bool {
        let Some(panel) = self.search.take() else { return false };
        let inside = panel.dom.owner_document().and_then(|document| document.active_element());
        let had_focus = panel.dom.contains(inside.as_ref().map(|inside| inside.unchecked_ref()));
        self.take_away(&panel.dom);
        // The listener that closes it still runs.
        view::queue_microtask(move || drop(panel));
        if had_focus {
            editor.focus();
        }
        editor.refresh_marks();
        true
    }

    pub fn open_go_to_line(&self, editor: &Editor) {
        if let Some(panel) = &*self.line.borrow() {
            panel.field.select();
            let _ = panel.field.focus();
            return;
        }
        let form = editor.make("form", "");
        let label = editor.make("label", "");
        let _ = label.append_with_str_1(&format!("{}: ", phrase(Phrase::GoToLine)));
        let field: HtmlInputElement = editor.make("input", "cm-textfield").unchecked_into();
        attribute(&field, "type", "text");
        attribute(&field, "name", "line");
        field.set_value(&editor.status().line.to_string());
        let _ = label.append_child(&field);
        let _ = form.append_child(&label);
        let _ = form.append_with_str_1(" ");
        let go = editor.make_text("button", "cm-button", &phrase(Phrase::Go));
        attribute(&go, "type", "submit");
        let _ = form.append_child(&go);
        let dom = editor.make("div", "cm-goto-line cm-dialog");
        let _ = dom.append_child(&form);
        let close = editor.make_text("button", "cm-dialog-close", "×");
        attribute(&close, "aria-label", &phrase(Phrase::Close));
        attribute(&close, "type", "button");
        let _ = dom.append_child(&close);
        let written = field.clone();
        let press = editor.with(move |editor, event: web::KeyboardEvent| match &*event.key() {
            "Escape" => {
                event.prevent_default();
                editor.panels.close_line(editor, None);
            }
            "Enter" => {
                event.prevent_default();
                editor.panels.close_line(editor, Some(&written.value()));
            }
            _ => {}
        });
        let written = field.clone();
        let submit = editor.with(move |editor, event: web::Event| {
            event.prevent_default();
            editor.panels.close_line(editor, Some(&written.value()));
        });
        let listeners = vec![
            Listener::new(&form, "keydown", press),
            Listener::new(&form, "submit", submit),
            Listener::new(&close, "click", editor.with(|editor, _: web::Event| editor.panels.close_line(editor, None))),
        ];
        self.put(editor, &dom);
        field.select();
        let _ = field.focus();
        self.line.replace(Some(LinePanel { dom, field, _listeners: listeners }));
    }
    fn close_line(&self, editor: &Editor, wanted: Option<&str>) {
        if let Some(panel) = self.line.take() {
            self.take_away(&panel.dom);
            view::queue_microtask(move || drop(panel));
            editor.focus();
        }
        if let Some(place) = wanted.and_then(|wanted| place_of_line(&editor.text(), editor.status().line, wanted)) {
            editor.go_to(place, place);
        }
    }

    pub fn open_problems(&self, editor: &Editor) {
        if let Some(panel) = &*self.problems.borrow() {
            let _ = panel.list.focus();
            return;
        }
        let dom = editor.make("div", "cm-panel-lint");
        let list = editor.make("ul", "");
        for (name, value) in [("tabindex", "0"), ("role", "listbox"), ("aria-label", &*phrase(Phrase::Diagnostics))] {
            attribute(&list, name, value);
        }
        let close = editor.make_text("button", "", "×");
        for (name, value) in [("type", "button"), ("name", "close"), ("aria-label", &*phrase(Phrase::Close))] {
            attribute(&close, name, value);
        }
        let _ = dom.append_child(&list);
        let _ = dom.append_child(&close);
        let press = editor.with(|editor, event: web::KeyboardEvent| {
            if event.ctrl_key() || event.alt_key() || event.meta_key() {
                return;
            }
            let step = |step: isize| editor.panels.step_problem(editor, step);
            match &*event.key() {
                "Escape" => {
                    editor.panels.close_problems();
                    editor.focus();
                }
                "ArrowUp" | "PageUp" => step(-1),
                "ArrowDown" | "PageDown" => step(1),
                "Home" => editor.panels.select_problem(editor, Some(0)),
                "End" => editor.panels.select_problem(editor, None),
                "Enter" => editor.focus(),
                _ => return,
            }
            event.prevent_default();
        });
        let click = editor.with(|editor, event: web::Event| {
            let target = event.target().map(|target| target.unchecked_into::<web::Node>());
            let index = editor.panels.problems.borrow().as_ref()
                .and_then(|panel| panel.rows.iter().position(|(_, row)| row.contains(target.as_ref())));
            if index.is_some() {
                editor.panels.select_problem(editor, index);
            }
        });
        let listeners = vec![
            Listener::new(&list, "keydown", press),
            Listener::new(&list, "click", click),
            Listener::new(&close, "click", editor.with(|editor, _: web::Event| editor.panels.close_problems())),
        ];
        self.put(editor, &dom);
        let selected = editor.problems().first().cloned();
        self.problems.replace(Some(ProblemPanel { dom, list: list.clone(), rows: Vec::new(), selected, _listeners: listeners }));
        self.problems_changed(editor);
        let _ = list.focus();
    }
    fn close_problems(&self) {
        if let Some(panel) = self.problems.take() {
            self.take_away(&panel.dom);
            view::queue_microtask(move || drop(panel));
        }
    }
    /// The rows again, as the problems are now.
    pub fn problems_changed(&self, editor: &Editor) {
        let mut open = self.problems.borrow_mut();
        let Some(panel) = &mut *open else { return };
        let problems = editor.problems();
        let same = panel.rows.len() == problems.len()
            && panel.rows.iter().zip(&problems).all(|((row, _), problem)| row.as_ref().is_some_and(|row| Rc::ptr_eq(row, problem)));
        if !same {
            panel.list.set_text_content(None);
            panel.rows = problems.iter().map(|problem| (Some(problem.clone()), editor.problem_row(problem))).collect();
            if panel.rows.is_empty() {
                let row = editor.make("li", "cm-diagnostic cm-diagnostic-info");
                let _ = row.append_child(&editor.make_text("span", "cm-diagnosticText", &phrase(Phrase::NoDiagnostics)));
                panel.rows.push((None, row));
            }
            for (index, (_, row)) in panel.rows.iter().enumerate() {
                attribute(row, "id", &format!("item_{index}"));
                attribute(row, "role", "option");
                let _ = panel.list.append_child(row);
            }
        }
        let main = editor.selection().main();
        let at_cursor = problems.iter().find(|problem| problem.from == main.from() && problem.to == main.to());
        let old = panel.selected.as_ref().and_then(|old| problems.iter().find(|problem| problem.message == old.message && problem.from == old.from));
        panel.selected = at_cursor.or(old).or(problems.first()).cloned();
        let _ = panel.list.remove_attribute("aria-activedescendant");
        for (problem, row) in &panel.rows {
            let on = problem.as_ref().zip(panel.selected.as_ref()).is_some_and(|(problem, selected)| Rc::ptr_eq(problem, selected));
            if on {
                attribute(row, "aria-selected", "true");
                attribute(&panel.list, "aria-activedescendant", &row.id());
                let (row, list) = (row.get_bounding_client_rect(), panel.list.get_bounding_client_rect());
                let off = (row.top() - list.top()).min(0.0) + (row.bottom() - list.bottom()).max(0.0);
                panel.list.set_scroll_top(panel.list.scroll_top() + off as i32);
            } else {
                let _ = row.remove_attribute("aria-selected");
            }
        }
    }
    fn step_problem(&self, editor: &Editor, step: isize) {
        let index = self.problems.borrow().as_ref().and_then(|panel| {
            let selected = panel.selected.as_ref()?;
            let at = panel.rows.iter().position(|(row, _)| row.as_ref().is_some_and(|row| Rc::ptr_eq(row, selected)))?;
            Some((at as isize + step).rem_euclid(panel.rows.len() as isize) as usize)
        });
        if index.is_some() {
            self.select_problem(editor, index);
        }
    }
    /// `None` is the last.
    fn select_problem(&self, editor: &Editor, index: Option<usize>) {
        let problem = {
            let mut open = self.problems.borrow_mut();
            let Some(panel) = &mut *open else { return };
            let row = panel.rows.get(index.unwrap_or(panel.rows.len() - 1));
            let Some(problem) = row.and_then(|(problem, _)| problem.clone()) else { return };
            panel.selected = Some(problem.clone());
            problem
        };
        editor.select(Selection::one(problem.from, problem.to));
        self.problems_changed(editor);
    }
}

/// `12`, `+3`, `-3`, `50%` and `12:5`.
fn place_of_line(text: &str, now: usize, wanted: &str) -> Option<usize> {
    let (sign, rest) = match wanted.as_bytes().first() {
        Some(b'+') => (1, &wanted[1..]),
        Some(b'-') => (-1, &wanted[1..]),
        _ => (0, wanted),
    };
    let (rest, percent) = rest.strip_suffix('%').map_or((rest, false), |rest| (rest, true));
    let (line, column) = rest.split_once(':').map_or((rest, None), |(line, column)| (line, Some(column)));
    let number = |text: &str| if text.is_empty() { Some(None) } else { text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse::<isize>().ok()) };
    let (line, column) = (number(line)?, column.map_or(Some(None), number)?);
    let lines = text.matches('\n').count() as isize + 1;
    let now = now as isize;
    let line = match line {
        Some(line) if percent => {
            let part = line as f64 / 100.0;
            let part = if sign == 0 { part } else { part * sign as f64 + now as f64 / lines as f64 };
            (lines as f64 * part).round() as isize
        }
        Some(line) if sign != 0 => now + line * sign,
        Some(line) => line,
        None => now,
    };
    let line = line.clamp(1, lines) as usize;
    let start = if line == 1 { 0 } else { text.match_indices('\n').nth(line - 2)?.0 + 1 };
    let end = text[start..].find('\n').map_or(text.len(), |end| start + end);
    Some(start + super::buffer::byte_at(&text[start..end], column.unwrap_or(0) as usize))
}

#[cfg(test)]
mod tests {
    use super::place_of_line;

    #[test]
    fn lines_are_found() {
        let text = "ab\ncd\nef\ngh";
        assert_eq!(place_of_line(text, 1, "3"), Some(6));
        assert_eq!(place_of_line(text, 1, "+1"), Some(3));
        assert_eq!(place_of_line(text, 3, "-1:1"), Some(4));
        assert_eq!(place_of_line(text, 1, "50%"), Some(3));
        assert_eq!(place_of_line(text, 1, "99:9"), Some(11));
        assert_eq!(place_of_line(text, 1, "x"), None);
    }
}
