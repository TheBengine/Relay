// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/ElementPicker.ts

//! Pointing at a part of the window writes its selector in the CSS.

use super::app_highlights::{div, editor_panel, exclude_editor_panel, highlight_host, show_host, window_size, APP_HIGHLIGHT_ATTRIBUTE};
use super::code::buffer::{Change, Kind, Selection};
use super::code::commands::{indent_of, Edit};
use super::code::tree::Kind as Css;
use super::code::view::{After, Editor};
use super::preferences::preferences;
use super::selectors::{describe_selector_matches, find_selector_matches, semantic_attributes};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, Event, EventTarget, Window};

const BLOCKED_EVENTS: [&str; 8] =
    ["pointerdown", "pointerup", "mousedown", "mouseup", "click", "dblclick", "auxclick", "contextmenu"];
const BOX_STYLE: &str = "position: absolute;box-sizing: border-box;border: 2px solid var(--brand-primary, #4641d9);\
background: color-mix(in srgb, var(--brand-primary, #4641d9) 18%, transparent);border-radius: 2px;display: none";
const MATCH_BOX_STYLE: &str =
    "position: absolute;box-sizing: border-box;border: 1px dashed var(--brand-primary, #4641d9);border-radius: 2px";
const LABEL_STYLE: &str = "position: absolute;max-width: min(560px, calc(100vw - 16px));padding: 4px 8px;border-radius: 4px;\
background: var(--brand-primary, #4641d9);color: var(--brand-primary-fill, #ffffff);\
font: 500 12px/1.4 var(--font-sans, system-ui, sans-serif);display: none";
const LABEL_LINE_STYLE: &str = "white-space: nowrap;overflow: hidden;text-overflow: ellipsis";
const LABEL_SELECTOR_STYLE: &str = "white-space: nowrap;overflow: hidden;text-overflow: ellipsis;direction: ltr;\
unicode-bidi: isolate;font-family: var(--font-mono, ui-monospace, monospace)";
const LIVE_REGION_STYLE: &str =
    "position: absolute;width: 1px;height: 1px;overflow: hidden;clip-path: inset(50%);white-space: nowrap";
const HINT_STYLE: &str = "position: absolute;bottom: 24px;transform: translateX(-50%);padding: 8px 12px;border-radius: 8px;\
background: var(--background-floating, #111214);color: var(--text-primary, #ffffff);\
box-shadow: 0 8px 24px rgba(0, 0, 0, 0.32);font: 500 14px/1.4 var(--font-sans, system-ui, sans-serif);text-align: center";
const MATCH_BOX_LIMIT: usize = 200;
const HINT_EDGE: f64 = 16.0;

struct Session {
    editor: Rc<Editor>,
    host: HtmlElement,
    frame: HtmlElement,
    match_layer: HtmlElement,
    label: HtmlElement,
    label_selector: HtmlElement,
    label_matches: HtmlElement,
    hint: HtmlElement,
    live_region: HtmlElement,
    target: RefCell<Option<Element>>,
    /// The way down again after going to a parent.
    children: RefCell<Vec<Element>>,
    drawing: RefCell<Option<Frame>>,
    listeners: RefCell<Vec<Listener>>,
    on_done: Box<dyn Fn()>,
}
thread_local! {
    static SESSION: RefCell<Option<Rc<Session>>> = const { RefCell::new(None) };
    static LAST_POINTER: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
}
rx::store! {
    fn active() -> Obs<bool> = Obs::new(false);
}

pub fn is_element_picker_active() -> bool {
    active().get()
}
/// While what it answers is kept.
pub fn track_last_pointer() -> Listener {
    let moved = |event: web::PointerEvent| LAST_POINTER.set(Some((event.client_x().into(), event.client_y().into())));
    Listener::with(&dom::window(), "pointermove", Listen { capture: true, passive: Some(true), ..Listen::default() }, moved)
}

fn ignored() -> String {
    format!("[data-quick-css-panel], [{APP_HIGHLIGHT_ATTRIBUTE}]")
}
fn is_ignored(element: &Element) -> bool {
    element.closest(&ignored()).ok().flatten().is_some()
}
fn element_selector(element: &Element, with_semantic_attributes: bool) -> String {
    let name = element.get_attribute("data-flx").unwrap_or_default().replace('\\', "\\\\").replace('"', "\\\"");
    let mut selector = format!("[data-flx=\"{name}\"]");
    if with_semantic_attributes {
        for (attribute, _) in semantic_attributes() {
            if element.has_attribute(attribute) {
                selector += &format!("[{attribute}]");
            }
        }
    }
    selector
}

/// Whether the place is in the part of a rule before its braces.
fn is_in_selector(editor: &Editor, text: &str, place: usize) -> bool {
    let tree = editor.tree();
    for index in tree.up(tree.at(place, true)) {
        match tree.kind(index) {
            Css::Declaration => return false,
            Css::Block => break,
            Css::RuleSet => return true,
            _ => {}
        }
    }
    let start = text[..place].rfind('\n').map_or(0, |end| end + 1);
    let before = text[start..place].trim_end();
    !before.is_empty() && !before.ends_with(['{', '}', ';'])
}
fn insert_selector(editor: &Editor, selector: &str) {
    let text = editor.text();
    let range = editor.selection().main();
    let (from, to) = (range.from(), range.to());
    let (insert, cursor) = if is_in_selector(editor, &text, from) {
        (selector.to_owned(), selector.len())
    } else {
        let start = text[..from].rfind('\n').map_or(0, |end| end + 1);
        let before = &text[start..from];
        let at_line_start = before.trim().is_empty();
        let line = text[start..].split('\n').next().unwrap_or_default();
        let indent = if at_line_start { before } else { indent_of(line) };
        let lead = if at_line_start { String::new() } else { format!("\n{indent}") };
        let opening = format!("{lead}{selector} {{\n{indent}{}", preferences().indent());
        (format!("{opening}\n{indent}}}"), opening.len())
    };
    let edit = Edit {
        changes: vec![Change::new(from, to, insert)],
        selection: Some(Selection::cursor(from + cursor)),
        kind: Kind::Other,
    };
    editor.apply(edit, After::default());
}

fn nearest_flx_element(target: Option<EventTarget>) -> Option<Element> {
    let target = target?.dyn_into::<Element>().ok().filter(|target| !is_ignored(target))?;
    target.closest("[data-flx]").ok().flatten()
}
fn parent_flx_element(element: &Element) -> Option<Element> {
    element.parent_element()?.closest("[data-flx]").ok().flatten()
}
fn flx_children(parent: Option<&Element>) -> Vec<Element> {
    let Some(scope) = parent.cloned().or_else(|| dom::document().document_element()) else { return Vec::new() };
    let Ok(all) = scope.query_selector_all("[data-flx]") else { return Vec::new() };
    let all = (0..all.length()).filter_map(|at| all.get(at)).map(|node| node.unchecked_into::<Element>());
    all.filter(|element| parent_flx_element(element).as_ref() == parent && !is_ignored(element)).collect()
}
fn sibling_flx_element(element: &Element, forward: bool) -> Option<Element> {
    let mut siblings = flx_children(parent_flx_element(element).as_ref());
    siblings.retain(|sibling| {
        let rect = sibling.get_bounding_client_rect();
        rect.width() > 0.0 || rect.height() > 0.0
    });
    let index = siblings.iter().position(|sibling| sibling == element)?;
    let count = siblings.len();
    (count >= 2).then(|| siblings[(index + if forward { 1 } else { count - 1 }) % count].clone())
}

fn px(element: &HtmlElement, name: &str, value: f64) {
    let _ = element.style().set_property(name, &format!("{value}px"));
}
fn display(element: &HtmlElement, value: &str) {
    let _ = element.style().set_property("display", value);
}

impl Session {
    fn place_hint(&self) {
        let (width, height) = window_size();
        let (mut start, mut end) = (0.0, width);
        if let Some(panel) = editor_panel().filter(|panel| panel.width() > 0.0 && panel.bottom() > height - 96.0) {
            if panel.left() >= width - panel.right() { end = panel.left() } else { start = panel.right() }
        }
        px(&self.hint, "left", (start + end) / 2.0);
        px(&self.hint, "max-width", (end - start - HINT_EDGE * 2.0).max(160.0));
    }
    fn draw_matches(&self, target: &Element, selector: &str) -> Str {
        self.match_layer.replace_children_with_node_0();
        let Some(matches) = find_selector_matches(selector) else { return Str::default() };
        for element in matches.elements.iter().take(MATCH_BOX_LIMIT).filter(|element| *element != target) {
            if let Some(frame) = super::app_highlights::frame(MATCH_BOX_STYLE, element) {
                let _ = self.match_layer.append_child(&frame);
            }
        }
        describe_selector_matches(&matches)
    }
    fn draw(&self) {
        exclude_editor_panel(&self.host);
        self.place_hint();
        let target = self.target.borrow().clone().filter(|element| element.is_connected());
        let shown = target.map(|target| (target.get_bounding_client_rect(), target));
        let Some((rect, target)) = shown.filter(|(rect, _)| rect.width() != 0.0 || rect.height() != 0.0) else {
            display(&self.frame, "none");
            display(&self.label, "none");
            return self.match_layer.replace_children_with_node_0();
        };
        display(&self.frame, "block");
        px(&self.frame, "left", rect.left());
        px(&self.frame, "top", rect.top());
        px(&self.frame, "width", rect.width());
        px(&self.frame, "height", rect.height());
        let selector = element_selector(&target, false);
        let matches = self.draw_matches(&target, &selector);
        self.label_selector.set_text_content(Some(&selector));
        self.label_matches.set_text_content(Some(&matches));
        let announced = if matches.is_empty() { selector } else { format!("{selector} {matches}") };
        if self.live_region.text_content().as_deref() != Some(&announced) {
            self.live_region.set_text_content(Some(&announced));
        }
        display(&self.label, "block");
        let (width, height) = window_size();
        let (label_width, label_height) = (f64::from(self.label.offset_width()), f64::from(self.label.offset_height()));
        let above = rect.top() - label_height - 4.0;
        let top = if above >= 0.0 { above } else { (rect.bottom() + 4.0).min(height - label_height) };
        px(&self.label, "left", rect.left().min(width - label_width - 8.0).max(8.0));
        px(&self.label, "top", top.max(0.0));
    }
    fn draw_soon(self: &Rc<Self>) {
        if self.drawing.borrow().is_none() {
            let this = Rc::downgrade(self);
            self.drawing.replace(Some(Frame::next(move |_| {
                if let Some(this) = this.upgrade() {
                    let done = this.drawing.take();
                    this.draw();
                    // Not while it still runs.
                    view::queue_microtask(move || drop(done));
                }
            })));
        }
    }
    fn point_at(self: &Rc<Self>, target: Option<Element>, children: Vec<Element>) {
        if *self.target.borrow() == target {
            return;
        }
        self.target.replace(target);
        self.children.replace(children);
        self.draw_soon();
    }
    fn finish(&self) {
        stop_element_picker();
        (self.on_done)();
    }
    fn pick(&self, with_semantic_attributes: bool) {
        let target = self.target.borrow().clone();
        if let Some(target) = target {
            insert_selector(&self.editor, &element_selector(&target, with_semantic_attributes));
            self.finish();
        }
    }

    fn blocked(self: &Rc<Self>, event: Event) {
        let target = event.target();
        if target.as_ref().and_then(|target| target.dyn_ref::<Element>()).is_some_and(is_ignored) {
            return;
        }
        event.prevent_default();
        event.stop_immediate_propagation();
        if event.type_() != "click" {
            return;
        }
        if let Some(target) = nearest_flx_element(target) {
            let inside = self.target.borrow().as_ref().is_some_and(|current| current.contains(Some(&target)));
            if !inside {
                self.point_at(Some(target), Vec::new());
            }
        }
        self.pick(event.unchecked_ref::<web::MouseEvent>().shift_key());
    }
    fn go(self: &Rc<Self>, key: &str) {
        let Some(target) = self.target.borrow().clone() else { return };
        match key {
            "ArrowUp" => {
                if let Some(parent) = parent_flx_element(&target) {
                    let mut children = self.children.borrow().clone();
                    children.push(target);
                    self.point_at(Some(parent), children);
                }
            }
            "ArrowDown" => {
                let mut children = self.children.borrow().clone();
                if let Some(child) = children.pop().filter(|element| element.is_connected()) {
                    self.point_at(Some(child), children);
                } else if let Some(first) = flx_children(Some(&target)).into_iter().next() {
                    self.point_at(Some(first), Vec::new());
                }
            }
            _ => {
                if let Some(sibling) = sibling_flx_element(&target, key == "ArrowRight") {
                    self.point_at(Some(sibling), Vec::new());
                }
            }
        }
    }
    fn key_down(self: &Rc<Self>, event: web::KeyboardEvent) {
        let key = event.key();
        let stop = || {
            event.prevent_default();
            event.stop_immediate_propagation();
        };
        if key == "Escape" || (event.ctrl_key() && event.shift_key() && key.eq_ignore_ascii_case("c")) {
            stop();
            self.finish();
        } else if event.alt_key() && matches!(key.as_str(), "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight") {
            stop();
            self.go(&key);
        } else if key == "Enter" && self.target.borrow().is_some() {
            stop();
            self.pick(event.shift_key());
        }
    }
}

pub fn stop_element_picker() {
    let Some(session) = SESSION.take() else { return };
    session.host.remove();
    active().set(false);
    // Its own listener can be the one that is running.
    let (listeners, drawing) = (session.listeners.take(), session.drawing.take());
    view::queue_microtask(move || drop((listeners, drawing)));
}
pub fn stop_element_picker_for(editor: &Rc<Editor>) {
    if SESSION.with_borrow(|session| session.as_ref().is_some_and(|session| Rc::ptr_eq(&session.editor, editor))) {
        stop_element_picker();
    }
}

pub fn start_element_picker(editor: &Rc<Editor>, hint: &str, start_at: Option<HtmlElement>, on_done: impl Fn() + 'static) {
    stop_element_picker();
    let hidden = |element: HtmlElement| {
        let _ = element.set_attribute("aria-hidden", "true");
        element
    };
    let session = Rc::new(Session {
        editor: editor.clone(),
        host: highlight_host(),
        match_layer: hidden(div("")),
        frame: hidden(div(BOX_STYLE)),
        label: hidden(div(LABEL_STYLE)),
        label_selector: div(LABEL_SELECTOR_STYLE),
        label_matches: div(LABEL_LINE_STYLE),
        hint: div(HINT_STYLE),
        live_region: div(LIVE_REGION_STYLE),
        target: RefCell::default(),
        children: RefCell::default(),
        drawing: RefCell::default(),
        listeners: RefCell::default(),
        on_done: Box::new(on_done),
    });
    let _ = session.label.append_with_node_2(&session.label_selector, &session.label_matches);
    let _ = session.hint.set_attribute("role", "status");
    session.hint.set_text_content(Some(hint));
    let _ = session.live_region.set_attribute("aria-live", "polite");
    for part in [&session.match_layer, &session.frame, &session.label, &session.hint, &session.live_region] {
        let _ = session.host.append_child(part);
    }
    show_host(&session.host);

    let window = dom::window();
    let mut listeners: Vec<Listener> = BLOCKED_EVENTS.iter().map(|kind| {
        Listener::with(&window, *kind, Listen::CAPTURE, with!((session) move |event: Event| session.blocked(event)))
    }).collect();
    listeners.push(Listener::with(&window, "pointermove", Listen::CAPTURE, with!((session) move |event: web::PointerEvent| {
        if let Some(target) = nearest_flx_element(event.target()) {
            session.point_at(Some(target), Vec::new());
        }
    })));
    listeners.push(Listener::with(&window, "scroll", Listen::CAPTURE, with!((session) move |_: Event| session.draw_soon())));
    listeners.push(Listener::new(&window, "resize", with!((session) move |_: Event| session.draw_soon())));
    let editor_window: Option<Window> = editor.root().owner_document().and_then(|document| document.default_view());
    for window in [Some(window.clone()), editor_window.filter(|other| *other != window)].into_iter().flatten() {
        listeners.push(Listener::with(&window, "keydown", Listen::CAPTURE, with!((session) move |event: web::KeyboardEvent| session.key_down(event))));
    }
    session.listeners.replace(listeners);
    SESSION.set(Some(session.clone()));
    active().set(true);

    let (width, height) = window_size();
    let (x, y) = LAST_POINTER.get().unwrap_or((width / 2.0, height / 2.0));
    let start = start_at.filter(|element| element.is_connected()).and_then(|element| nearest_flx_element(Some(element.into())));
    let under = || nearest_flx_element(dom::document().element_from_point(x as f32, y as f32).map(Into::into));
    session.point_at(start.or_else(under), Vec::new());
    session.draw_soon();
}
