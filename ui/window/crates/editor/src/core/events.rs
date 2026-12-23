// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalEvents.ts

//! Listens to the field's element and turns the browser's events into commands.

use super::commands::*;
use super::dom;
use super::dom_selection::{from_page_after, is_captured};
use super::editor::{Editor, WeakEditor};
use super::input::{self, Drag};
use super::node::{format, ROOT};
use super::selection::RangeSel;
use super::update::{self, UpdateOptions};
use super::{composition, mouse};
use rustc_hash::FxHashMap;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::{Listen, Listener};
use wasm_bindgen::JsCast;
use web_sys::{
    CompositionEvent, Event, FocusOptions, HtmlElement, InputEvent, KeyboardEvent, MouseEvent, Node, PointerEvent,
    Selection,
};

pub use super::input::InputState;

thread_local! {
    static EDITORS: RefCell<FxHashMap<u32, WeakEditor>> = RefCell::default();
}

/// The listeners on the field's element.
pub struct Attached {
    id: u32,
    listeners: Vec<Listener>,
    off: Vec<Off>,
}
impl Drop for Attached {
    fn drop(&mut self) {
        self.listeners.clear();
        self.off.drain(..).for_each(|off| off());
        EDITORS.with_borrow_mut(|editors| editors.remove(&self.id));
    }
}

/// The element of the field with this number.
pub(super) fn root_of(id: u32) -> Option<HtmlElement> {
    EDITORS.with_borrow(|editors| editors.get(&id)?.upgrade())?.root_element()
}

pub(super) fn focus_quietly(root: &HtmlElement) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = root.focus_with_options(&options);
}

/// What the field does when nobody else takes the event.
fn defaults(editor: &Editor) -> Vec<Off> {
    vec![
        editor.on_command(BEFORE_INPUT, Priority::Editor, input::before_input),
        editor.on_command(INPUT, Priority::Editor, input::input),
        editor.on_command(COMPOSITION_START, Priority::Editor, composition::composition_start),
        editor.on_command(COMPOSITION_END, Priority::Editor, composition::composition_end),
        editor.on_command(KEY_DOWN, Priority::Editor, key_down),
    ]
}

pub(super) fn attach(editor: &Editor, root: &HtmlElement) -> Attached {
    listen_to_selection();
    dom::set_editor(root, editor.id());
    EDITORS.with_borrow_mut(|editors| editors.insert(editor.id(), editor.downgrade()));
    let mut listeners = Vec::new();
    let mut on = |kind: &'static str, always: bool, run: fn(&Editor, Event)| {
        let weak = editor.downgrade();
        listeners.push(Listener::new(root, kind, move |event: Event| {
            if let Some(editor) = weak.upgrade().filter(|editor| always || editor.is_editable()) {
                run(&editor, event);
            }
        }));
    };
    on("blur", false, |editor, event| {
        editor.0.input.breaks_line.set(false);
        editor.dispatch(BLUR, event);
    });
    on("click", true, |editor, event| on_click(editor, event.unchecked_into()));
    on("compositionend", false, |editor, event| {
        editor.dispatch(COMPOSITION_END, event.unchecked_into::<CompositionEvent>());
    });
    on("compositionstart", false, |editor, event| {
        editor.dispatch(COMPOSITION_START, event.unchecked_into::<CompositionEvent>());
    });
    on("copy", true, |editor, event| {
        editor.dispatch(COPY, Some(event));
    });
    on("cut", false, |editor, event| {
        editor.dispatch(CUT, Some(event));
    });
    on("dragend", false, |editor, event| {
        editor.dispatch(DRAGEND, event);
    });
    on("dragover", false, |editor, event| {
        editor.dispatch(DRAGOVER, event);
    });
    on("dragstart", false, |editor, event| {
        editor.dispatch(DRAGSTART, event);
    });
    on("drop", false, |editor, event| {
        editor.dispatch(DROP, event);
    });
    on("focus", false, |editor, event| {
        editor.dispatch(FOCUS, event);
    });
    on("input", false, |editor, event| on_input(editor, event.unchecked_into()));
    on("keydown", false, |editor, event| on_key_down(editor, event.unchecked_into()));
    on("paste", false, |editor, event| {
        editor.dispatch(PASTE, event);
    });
    on("pointerdown", false, |editor, event| on_pointer_down(editor, event.unchecked_into()));
    on("beforeinput", false, |editor, event| on_before_input(editor, event.unchecked_into()));
    let mut off = defaults(editor);
    listeners.extend(listen_to_mouse(editor, root, &mut off));
    Attached { id: editor.id(), listeners, off }
}

fn on_click(editor: &Editor, event: MouseEvent) {
    editor.update_sync_with(UpdateOptions::default(), || {
        let last = update::previous_selection();
        if let Some(native) = dom::selection() {
            match update::selection() {
                Some(selection) => {
                    let anchor = &selection.anchor;
                    let is_empty_field = !anchor.is_text()
                        && anchor.offset() == 0
                        && selection.is_collapsed()
                        && !anchor.key().is_root()
                        && ROOT.size() == 1
                        && anchor.key().top_level().is_some_and(|top| top.is_empty());
                    if is_empty_field && last.as_ref() == Some(&selection) {
                        let _ = native.remove_all_ranges();
                        selection.set_dirty(true);
                    }
                }
                None => {
                    let pointer = event.dyn_ref::<PointerEvent>().map(|event| event.pointer_type());
                    if matches!(pointer.as_deref(), Some("touch" | "pen")) && native.anchor_node().is_some() {
                        update::set_selection(from_page_after(last, editor, Some(&event)));
                    }
                }
            }
        }
        editor.dispatch(CLICK, event.clone());
    });
}

fn on_pointer_down(editor: &Editor, event: PointerEvent) {
    let is_mouse = !matches!(event.pointer_type().as_str(), "touch" | "pen");
    let Some(target) = dom::target_node(event.target()).filter(|_| is_mouse && event.button() == 0) else { return };
    editor.update_sync_with(UpdateOptions::default(), || {
        if !dom::captures_selection(&target, editor.id()) {
            editor.0.input.from_mouse_down.set(true);
        }
    });
}

/// The event belongs to a chip, or to a field inside one.
fn is_for_chip(event: &Event, editor: &Editor) -> bool {
    let captures = |node: &Node| dom::captures_selection(node, editor.id());
    if dom::target_node(event.target()).is_some_and(|target| dom::as_html(&target).is_some() && captures(&target)) {
        return true;
    }
    let active = dom::active_element();
    let inside = editor.root_element().zip(active).filter(|(root, active)| root.contains(Some(active)));
    inside.is_some_and(|(_, active)| captures(&active) || is_captured(Some(&active), editor))
}

fn on_before_input(editor: &Editor, event: InputEvent) {
    if matches!(event.input_type().as_str(), "deleteCompositionText" | "insertCompositionText") {
        return;
    }
    let options = UpdateOptions { event: Some(event.clone().into()), ..UpdateOptions::default() };
    editor.update_sync_with(options, || {
        if !is_for_chip(&event, editor) {
            editor.dispatch(BEFORE_INPUT, event.clone());
        }
    });
}
fn on_input(editor: &Editor, event: InputEvent) {
    event.stop_propagation();
    let options = UpdateOptions { event: Some(event.clone().into()), ..UpdateOptions::default() };
    editor.update_sync_with(options, || {
        if !is_for_chip(&event, editor) {
            editor.dispatch(INPUT, event.clone());
        }
    });
    editor.0.input.unprocessed.take();
}

fn on_key_down(editor: &Editor, event: KeyboardEvent) {
    editor.0.input.last_key_down.set(event.time_stamp());
    *editor.0.input.last_key.borrow_mut() = Some(event.key());
    if !editor.is_composing() {
        editor.dispatch(KEY_DOWN, event);
    }
}

const ALT: u8 = 1;
const CTRL: u8 = 2;
const META: u8 = 4;
const SHIFT: u8 = 8;

fn key_down(event: &KeyboardEvent) -> bool {
    let Some(editor) = update::editor() else { return false };
    let bit = |on: bool, bit: u8| if on { bit } else { 0 };
    let held = bit(event.alt_key(), ALT)
        | bit(event.ctrl_key(), CTRL)
        | bit(event.meta_key(), META)
        | bit(event.shift_key(), SHIFT);
    let key = event.key().to_lowercase();
    if !shortcut(&editor, event, &key, held) && !(key.len() == 1 && key.is_ascii()) {
        // Where the keyboard writes other letters, the key's place counts.
        if let Some(letter) = event.code().strip_prefix("Key") {
            shortcut(&editor, event, &letter.to_lowercase(), held);
        }
    }
    if held != 0 {
        editor.dispatch(KEY_MODIFIER, event.clone());
    }
    true
}

fn shortcut(editor: &Editor, event: &KeyboardEvent, key: &str, held: u8) -> bool {
    let plain = held & !SHIFT == 0;
    let command = match key {
        "arrowright" if plain => KEY_ARROW_RIGHT,
        "arrowleft" if plain => KEY_ARROW_LEFT,
        "arrowup" if held & !(SHIFT | ALT) == 0 => KEY_ARROW_UP,
        "arrowdown" if held & !(SHIFT | ALT) == 0 => KEY_ARROW_DOWN,
        " " => KEY_SPACE,
        "backspace" if plain => KEY_BACKSPACE,
        "escape" => KEY_ESCAPE,
        "delete" if held == 0 => KEY_DELETE,
        "tab" if plain => KEY_TAB,
        "home" if plain => MOVE_TO_START,
        "end" if plain => MOVE_TO_END,
        "enter" => {
            let breaks_line = &editor.0.input.breaks_line;
            breaks_line.set(held & SHIFT != 0);
            editor.dispatch(KEY_ENTER, Some(event.clone()));
            if event.default_prevented() {
                breaks_line.set(false);
            }
            return true;
        }
        "a" if held == CTRL => {
            event.prevent_default();
            SELECT_ALL
        }
        "backspace" | "delete" if held == CTRL => {
            event.prevent_default();
            editor.dispatch(DELETE_WORD, key == "backspace");
            return true;
        }
        "b" | "u" | "i" if held == CTRL => {
            event.prevent_default();
            let flag = match key {
                "b" => format::BOLD,
                "u" => format::UNDERLINE,
                _ => format::ITALIC,
            };
            editor.dispatch(FORMAT_TEXT, flag);
            return true;
        }
        "z" | "y" if held == CTRL || (key == "z" && held == CTRL | SHIFT) => {
            event.prevent_default();
            editor.dispatch(if key == "z" && held == CTRL { UNDO } else { REDO }, ());
            return true;
        }
        _ => return false,
    };
    editor.dispatch(command, event.clone());
    true
}

/// `$selectMouseDown`: takes the selection from the page.
fn select_pressed(editor: &Editor, native: &Selection, event: &Event) {
    EDITORS.with_borrow(|editors| {
        for editor in editors.values().filter_map(WeakEditor::upgrade) {
            editor.0.input.from_mouse_down.set(false);
        }
    });
    if native.anchor_node().is_some() {
        update::set_selection(from_page_after(update::previous_selection(), editor, Some(event)));
    }
}

fn listen_to_selection() {
    thread_local! {
        static LISTENING: Cell<bool> = const { Cell::new(false) };
    }
    if LISTENING.replace(true) {
        return;
    }
    let listener = Listener::new(&view::dom::document(), "selectionchange", |event: Event| {
        let target = dom::target_node(event.target());
        if target.is_some_and(|target| matches!(target.node_name().as_str(), "INPUT" | "TEXTAREA")) {
            return;
        }
        let Some(native) = dom::selection() else { return };
        let near = |node: &Node| Some(dom::editor_near(node)).filter(|id| *id != 0);
        let id = native.anchor_node().and_then(|node| near(&node));
        let id = id.or_else(|| dom::active_element().and_then(|active| near(&active)));
        let editor = id.and_then(|id| EDITORS.with_borrow(|editors| editors.get(&id).and_then(WeakEditor::upgrade)));
        let Some(editor) = editor else { return };
        if editor.0.input.from_mouse_down.get() {
            editor.update_sync_with(UpdateOptions::default(), || select_pressed(&editor, &native, &event));
        }
        input::selection_changed(&editor, &native);
    });
    listener.forever();
}

fn is_refused_press(event: &MouseEvent) -> bool {
    event.type_() == "mousedown" && event.default_prevented()
}

/// Follows the mouse while its button is held down.
fn on_drag(editor: &Editor, event: PointerEvent, press: &RefCell<Option<PointerEvent>>) {
    let state = &editor.0.input;
    if press.borrow().as_ref().is_some_and(|press| press.default_prevented()) && event.buttons() == 0 {
        state.from_mouse_down.set(false);
    }
    let Some(drag) = state.drag.borrow().clone().filter(|_| event.pointer_type() == "mouse") else { return };
    let drag = drag.event;
    let released = event.type_() == "pointerup";
    if event.type_() == "pointercancel" || (!released && event.buttons() != 1) {
        state.drag.take();
        return;
    }
    let next = Drag { event: event.clone().into(), adjusted: Rc::default() };
    *state.drag.borrow_mut() = (!released).then_some(next);
    let Ok(moved) = Event::new("selectionchange") else { return };
    editor.update_sync_with(UpdateOptions::default(), || {
        let Some(native) = dom::selection() else { return };
        if drag.type_() != "mousedown" {
            if released && update::selection().is_some() {
                if let Some(selection) = from_page_after(update::previous_selection(), editor, Some(&moved)) {
                    update::set_selection(Some(selection));
                }
            }
            let focus = if released { native.focus_node() } else { None };
            return mouse::adjust(editor, &event, focus.as_ref());
        }
        let selected = from_page_after(None, editor, None);
        if is_refused_press(&drag) || (!drag.shift_key() && selected.is_some_and(|it| !it.is_collapsed())) {
            state.drag.take();
        } else if state.from_mouse_down.get() {
            select_pressed(editor, &native, &moved);
            mouse::adjust(editor, &drag, native.focus_node().as_ref());
            let pressed = update::selection().filter(RangeSel::is_collapsed);
            if let Some(pressed) = pressed.filter(|it| update::previous_selection().as_ref() != Some(it)) {
                input::update_caret_format(editor, &pressed);
            }
        }
    });
}

fn listen_to_mouse(editor: &Editor, root: &HtmlElement, off: &mut Vec<Off>) -> Vec<Listener> {
    let press: Rc<RefCell<Option<PointerEvent>>> = Rc::default();
    let document = view::dom::document();
    let mut listeners = Vec::new();
    for kind in ["pointercancel", "pointermove", "pointerup"] {
        let (weak, press) = (editor.downgrade(), press.clone());
        listeners.push(Listener::with(&document, kind, Listen::CAPTURE, move |event: PointerEvent| {
            if let Some(editor) = weak.upgrade() {
                on_drag(&editor, event, &press);
            }
        }));
    }
    let end = || {
        let weak = editor.downgrade();
        move || {
            if let Some(editor) = weak.upgrade() {
                editor.0.input.drag.take();
            }
        }
    };
    let ended = end();
    off.push(editor.on_editable(move |_| ended()));
    let ended = end();
    listeners.push(Listener::new(&view::dom::window(), "blur", move |_: Event| ended()));
    for kind in ["contextmenu", "dragstart"] {
        let ended = end();
        listeners.push(Listener::new(root, kind, move |_: Event| ended()));
    }
    let ended = end();
    listeners.push(Listener::new(root, "keydown", move |event: KeyboardEvent| {
        if !event.get_modifier_state(&event.key()) {
            ended();
        }
    }));
    let weak = editor.downgrade();
    listeners.push(Listener::new(root, "mousedown", move |event: MouseEvent| {
        let Some(editor) = weak.upgrade() else { return };
        let is_drag = event.button() == 0
            && event.detail() == 1
            && !event.default_prevented()
            && *editor.0.input.last_pointer.borrow() == "mouse"
            && editor.is_editable()
            && !editor.is_composing()
            && !dom::target_node(event.target()).is_some_and(|it| dom::captures_selection(&it, editor.id()));
        *editor.0.input.drag.borrow_mut() = is_drag.then(|| Drag { event, adjusted: Rc::default() });
    }));
    let weak = editor.downgrade();
    listeners.push(Listener::with(root, "pointerdown", Listen::CAPTURE, move |event: PointerEvent| {
        if let Some(editor) = weak.upgrade() {
            *editor.0.input.last_pointer.borrow_mut() = event.pointer_type();
        }
        *press.borrow_mut() = Some(event);
    }));
    listeners
}
