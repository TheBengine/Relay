// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssHover.ts

//! The boxes over the text: what is wrong there, what a variable is worth, what a selector finds.

use super::buffer::Selection;
use super::lint::{Problem, Severity};
use super::page::{style, Rect};
use super::super::app_highlights::show_app_highlights;
use super::super::selectors::{describe_selector_matches, find_selector_matches};
use super::super::specificity::selector_specificity;
use super::super::variable_info::{info_line, variable_group_label, variable_info};
use super::tree::Kind;
use super::view::Editor;
use base::tr;
use css::QuickCssEditorChrome as styles;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use ui_base::theme::theme_variable;
use view::prelude::*;
use view::web;

const HOVER_MS: i32 = 300;

struct Shown {
    dom: HtmlElement,
    at: Range<usize>,
    /// Under the pointer, not at the cursor.
    hover: bool,
    _marked: Option<Cleanup>,
}

#[derive(Default)]
pub struct Tooltips {
    shown: RefCell<Option<Shown>>,
    timer: RefCell<Option<Timer>>,
    pointer: Cell<(f64, f64)>,
}

/// Beside a place of the text, on the wanted side when there is room.
pub fn place_beside(dom: &HtmlElement, at: Rect, above: bool) {
    let window = dom.owner_document().and_then(|document| document.document_element());
    let (width, height) = window.map_or((0, 0), |root| (root.client_width(), root.client_height()));
    let (width, height) = (f64::from(width), f64::from(height));
    // As wide as its contents only once it stands free.
    style(dom, "position", "fixed");
    let own = Rect::of_element(dom);
    let (own_width, own_height) = (own.right - own.left, own.bottom - own.top);
    let (over, under) = (at.top, height - at.bottom);
    let above = if above { over >= own_height || over > under } else { under < own_height && over > under };
    style(dom, "left", &format!("{}px", at.left.min(width - own_width).max(0.0)));
    style(dom, "top", &format!("{}px", if above { at.top - own_height } else { at.bottom }));
    let _ = dom.class_list().toggle_with_force("cm-tooltip-above", above);
    let _ = dom.class_list().toggle_with_force("cm-tooltip-below", !above);
}

impl Tooltips {
    pub fn clear(&self) {
        self.timer.take();
        if let Some(shown) = self.shown.take() {
            shown.dom.remove();
        }
    }
    pub fn clear_at_cursor(&self) {
        if self.shown.borrow().as_ref().is_some_and(|shown| !shown.hover) {
            self.clear();
        }
    }
    /// Whether there was one.
    pub fn close_at_cursor(&self) -> bool {
        let shown = self.shown.borrow().as_ref().is_some_and(|shown| !shown.hover);
        self.clear_at_cursor();
        shown
    }
    pub fn place(&self, editor: &Editor) {
        if let Some(shown) = &*self.shown.borrow() {
            place_beside(&shown.dom, editor.page.borrow().coords(shown.at.start, true), true);
        }
    }
}

impl Editor {
    pub(super) fn problem_row(&self, problem: &Problem) -> HtmlElement {
        let severity = if problem.severity == Severity::Error { "error" } else { "warning" };
        let row = self.make("li", &format!("cm-diagnostic cm-diagnostic-{severity}"));
        let _ = row.append_child(&self.make_text("span", "cm-diagnosticText", &problem.message));
        row
    }
    fn problems_box(&self, place: usize) -> Option<(HtmlElement, Range<usize>)> {
        let problems = self.problems();
        let mut problems = problems.iter().filter(|problem| problem.from <= place && place <= problem.to).peekable();
        problems.peek()?;
        let list = self.make("ul", "cm-tooltip-lint");
        let mut at = usize::MAX..0;
        for problem in problems {
            let _ = list.append_child(&self.problem_row(problem));
            at = at.start.min(problem.from)..at.end.max(problem.to);
        }
        Some((list, at))
    }
    /// What there is to say about the variable or the selector there.
    fn info_box(&self, place: usize, before: bool) -> Option<(HtmlElement, Range<usize>, Option<Cleanup>)> {
        let text = self.text();
        let tree = self.tree();
        let inner = tree.at(place, before);
        let document = self.page.borrow().document.clone();
        let dom = self.make("div", styles::hover);
        let add = |line: HtmlElement| {
            let _ = dom.append_child(&line);
        };
        if tree.kind(inner) == Kind::VariableName {
            let name = tree.text(inner, &text);
            add(info_line(&document, styles::hoverTitle, name));
            if let Some(variable) = theme_variable(name) {
                add(info_line(&document, styles::hoverMuted, &variable_group_label(variable)));
            }
            add(variable_info(&document, name));
            return Some((dom, tree.nodes[inner].from..tree.nodes[inner].to, None));
        }
        let mut around = tree.up(inner).take_while(|index| !matches!(tree.kind(*index), Kind::Block | Kind::Declaration));
        let rule = around.find(|index| tree.kind(*index) == Kind::RuleSet)?;
        let mut parts = tree.children(rule).filter(|index| tree.kind(*index) == Kind::Selector);
        let part = parts.find(|index| tree.nodes[*index].from <= place && place <= tree.nodes[*index].to)?;
        let end = tree.block(rule).map_or(tree.nodes[rule].to, |block| tree.nodes[block].from);
        let list = text[tree.nodes[rule].from..end].trim();
        add(info_line(&document, styles::hoverTitle, list));
        let mut marked = None;
        if let Some(matches) = find_selector_matches(list) {
            add(info_line(&document, "", &describe_selector_matches(&matches)));
            if !matches.elements.is_empty() {
                marked = Some(show_app_highlights(&matches.elements));
            }
        }
        let [a, b, c] = selector_specificity(tree.text(part, &text).trim());
        add(info_line(&document, styles::hoverMuted, &tr!("Specificity {a}, {b}, {c}", a = a, b = b, c = c)));
        Some((dom, tree.nodes[part].from..tree.nodes[part].to, marked))
    }

    pub(super) fn show_info_at_cursor(&self) -> bool {
        let head = self.selection().main().head;
        let Some((dom, at, marked)) = self.info_box(head, false).or_else(|| self.info_box(head, true)) else { return false };
        let _ = dom.class_list().add_1("cm-tooltip");
        self.show_box(Shown { dom, at, hover: false, _marked: marked });
        true
    }
    fn show_box(&self, shown: Shown) {
        self.tooltips.clear();
        let _ = self.root().append_child(&shown.dom);
        self.tooltips.shown.replace(Some(shown));
        self.tooltips.place(self);
    }
    fn hover_box(&self, sections: Vec<HtmlElement>) -> HtmlElement {
        let host = self.make("div", "cm-tooltip-hover cm-tooltip");
        for section in sections {
            let _ = section.class_list().add_1("cm-tooltip-section");
            let _ = host.append_child(&section);
        }
        host
    }

    pub(super) fn listen_to_hover(self: &Rc<Self>) {
        let moving = self.with(|editor, event: web::MouseEvent| {
            let at = (f64::from(event.client_x()), f64::from(event.client_y()));
            editor.tooltips.pointer.set(at);
            let shown = editor.tooltips.shown.borrow().as_ref().filter(|shown| shown.hover).map(|shown| (shown.dom.clone(), shown.at.clone()));
            if let Some((dom, range)) = shown {
                let own = Rect::of_element(&dom);
                let over = own.left - 4.0 <= at.0 && at.0 <= own.right + 4.0 && own.top - 4.0 <= at.1 && at.1 <= own.bottom + 4.0;
                if over || editor.place_under(at).is_some_and(|place| range.start <= place && place <= range.end) {
                    return;
                }
                editor.tooltips.clear();
            }
            if event.buttons() != 0 || editor.tooltips.shown.borrow().is_some() {
                editor.tooltips.timer.take();
                return;
            }
            let this = editor.weak();
            editor.tooltips.timer.replace(Some(Timer::after(HOVER_MS, move || {
                if let Some(editor) = this.upgrade() {
                    editor.show_hover();
                }
            })));
        });
        let leave = self.with(|editor, _: web::Event| {
            if editor.tooltips.shown.borrow().as_ref().is_some_and(|shown| shown.hover) {
                editor.tooltips.clear();
            }
            editor.tooltips.timer.take();
        });
        let root = self.root();
        self.listeners.borrow_mut().extend([Listener::new(&root, "mousemove", moving), Listener::new(&root, "mouseleave", leave)]);
    }
    /// The place of the letter under the pointer.
    fn place_under(&self, (x, y): (f64, f64)) -> Option<usize> {
        let page = self.page.borrow();
        let view = Rect::of_element(&page.content);
        if x < view.left || x > view.right || y < view.top || y > view.bottom {
            return None;
        }
        let place = page.place_at(x, y);
        let near = |rect: Rect| rect.top - 2.0 <= y && y <= rect.bottom + 2.0 && (rect.left - x).abs() < 10.0;
        (near(page.coords(place, true)) || near(page.coords(place, false))).then_some(place)
    }
    fn show_hover(self: &Rc<Self>) {
        let (x, _) = self.tooltips.pointer.get();
        let Some(place) = self.place_under(self.tooltips.pointer.get()) else { return };
        let before = x < self.page.borrow().coords(place, true).left;
        let problems = self.problems_box(place);
        let info = self.info_box(place, before);
        if problems.is_none() && info.is_none() {
            return;
        }
        let mut at = usize::MAX..0;
        let mut sections = Vec::new();
        let mut marked = None;
        if let Some((section, range)) = problems {
            at = range;
            sections.push(section);
        }
        if let Some((section, range, frames)) = info {
            at = at.start.min(range.start)..at.end.max(range.end);
            sections.push(section);
            marked = frames;
        }
        let dom = self.hover_box(sections);
        self.show_box(Shown { dom, at, hover: true, _marked: marked });
    }

    pub(super) fn next_problem(&self) -> bool {
        let main = self.selection().main();
        let problems = self.problems();
        let Some(next) = problems.iter().find(|problem| problem.from > main.to()).or(problems.first()) else { return false };
        if next.from == main.from() && next.to == main.to() {
            return false;
        }
        self.select(Selection::one(next.from, next.to));
        if let Some((section, at)) = self.problems_box(next.from) {
            let dom = self.hover_box(vec![section]);
            self.show_box(Shown { dom, at, hover: true, _marked: None });
        }
        true
    }
}
