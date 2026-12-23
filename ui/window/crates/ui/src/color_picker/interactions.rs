// SPDX-License-Identifier: AGPL-3.0-or-later
// After useFocusVisible, useFocusRing, useHover and usePress of react-aria

use std::cell::Cell;
use ui_base::utils::later;
use view::prelude::*;
use view::web::{Element, FocusOptions};
use view::{Listen, Listener};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Modality {
    Pointer,
    Keyboard,
    Virtual,
}
thread_local! {
    static MODALITY: Cell<Option<Modality>> = const { Cell::new(None) };
    static IS_WATCHING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn focus_without_scrolling(element: &Element) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.focus_with_options(&options);
    }
}

fn is_valid_key(event: &web::KeyboardEvent) -> bool {
    let held = event.meta_key() || event.alt_key() || event.ctrl_key();
    !held && !matches!(event.key().as_str(), "Control" | "Shift" | "Meta")
}

/// Learns from now on what the user acts with.
fn watch_modality() {
    if IS_WATCHING.replace(true) {
        return;
    }
    let document = dom::document();
    for kind in ["keydown", "keyup"] {
        Listener::with(&document, kind, Listen::CAPTURE, |event: web::KeyboardEvent| {
            if is_valid_key(&event) {
                MODALITY.set(Some(Modality::Keyboard));
            }
        })
        .forever();
    }
    for kind in ["pointerdown", "pointermove", "pointerup"] {
        Listener::with(&document, kind, Listen::CAPTURE, |_: web::Event| MODALITY.set(Some(Modality::Pointer))).forever();
    }
    Listener::with(&document, "click", Listen::CAPTURE, |event: web::MouseEvent| {
        if is_virtual_click(&event) {
            MODALITY.set(Some(Modality::Virtual));
        }
    })
    .forever();
}

/// `element.click()` makes a click that is no `PointerEvent`: asked for its pointer it would stop the whole window.
fn is_virtual_click(event: &web::MouseEvent) -> bool {
    event.detail() == 0 && event.dyn_ref::<web::PointerEvent>().is_none_or(|event| event.pointer_type().is_empty())
}

fn is_focus_visible() -> bool {
    MODALITY.get() != Some(Modality::Pointer)
}

fn mark(on: bool) -> Option<&'static str> {
    on.then_some("true")
}

/// `data-focused` and `data-focus-visible`, and what to put on the element whose focus counts.
pub(super) fn use_focus_ring() -> (Attrs, Attrs) {
    watch_modality();
    let focused = use_state(|| false);
    let visible = use_state(|| false);
    let is_focused = focused.get();
    use_effect(is_focused, move || {
        is_focused.then(|| {
            let document = dom::document();
            let key = |kind| {
                Listener::with(&document, kind, Listen::CAPTURE, move |event: web::KeyboardEvent| {
                    if is_valid_key(&event) {
                        visible.set(is_focus_visible());
                    }
                })
            };
            let press = Listener::with(&document, "pointerdown", Listen::CAPTURE, move |_: web::Event| visible.set(false));
            let listeners = [key("keydown"), key("keyup"), press];
            move || drop(listeners)
        })
    });
    let change = move |is_focused: bool| {
        focused.set(is_focused);
        visible.set(is_focused && is_focus_visible());
    };
    let state = Attrs::new().set("data-focused", mark(is_focused)).set("data-focus-visible", mark(is_focused && visible.get()));
    let on_input = Attrs::new().on("focusin", move |_: FocusEvent| change(true)).on("focusout", move |_: FocusEvent| change(false));
    (state, on_input)
}

/// `data-hovered` and what tells it.
pub(super) fn use_hover(is_disabled: bool) -> Attrs {
    let hovered = use_state(|| None::<Element>);
    let is_hovered = hovered.with(Option::is_some);
    // An element that is taken away from under the pointer does not say so.
    use_effect((is_hovered, is_disabled), move || {
        if is_disabled {
            hovered.set(None);
        }
        (is_hovered && !is_disabled).then(|| {
            Listener::with(&dom::document(), "pointerover", Listen::CAPTURE, move |event: web::PointerEvent| {
                let target = event.target().and_then(|target| target.dyn_into::<web::Node>().ok());
                if untracked(|| hovered.with(|element| element.as_ref().is_some_and(|element| !element.contains(target.as_ref())))) {
                    hovered.set(None);
                }
            })
        })
    });
    Attrs::new()
        .set("data-hovered", mark(is_hovered))
        .on("pointerenter", move |event: PointerEvent| {
            if !is_disabled && event.pointer_type() != "touch" {
                hovered.set(Some(event.current_target()));
            }
        })
        .on("pointerleave", move |event: PointerEvent| {
            if event.pointer_type() != "touch" {
                hovered.set(None);
            }
        })
}

#[derive(Default)]
struct Press {
    /// The pointer that presses.
    pointer: Option<i32>,
    target: Option<HtmlElement>,
    _listener: Option<Listener>,
    timer: Option<Timer>,
}

/// Whether the button is pressed, and what makes it one. A press counts when it ends on the button.
pub(super) fn use_press(is_disabled: bool, on_press: impl Fn() + 'static) -> (bool, Attrs) {
    let pressed = use_state(|| false);
    let press = use_ref(Press::default);
    let on_press = use_latest(move |()| on_press());
    let end = move || {
        let ended = press.replace(Press::default());
        if let Some(target) = &ended.target {
            let style = target.style();
            if style.get_property_value("user-select").is_ok_and(|value| value == "none") {
                let _ = style.remove_property("user-select");
            }
            if target.get_attribute("style").is_some_and(|style| style.is_empty()) {
                let _ = target.remove_attribute("style");
            }
        }
        pressed.set(false);
        later(ended);
    };
    use_effect((), move || move || drop(press.replace(Press::default())));
    let on_key_down = with!((on_press) move |event: KeyboardEvent| {
        let key = event.key();
        if !matches!(key.as_str(), "Enter" | " ") {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if is_disabled || event.repeat() || untracked(|| pressed.get()) {
            return;
        }
        pressed.set(true);
        let button = event.current_target();
        let up = Listener::with(&dom::document(), "keyup", Listen::CAPTURE, with!((on_press) move |event: web::KeyboardEvent| {
            if matches!(event.key().as_str(), "Enter" | " ") {
                event.prevent_default();
                let target = event.target().and_then(|target| target.dyn_into::<web::Node>().ok());
                let counts = button.contains(target.as_ref());
                end();
                if counts {
                    on_press.call(());
                }
            }
        }));
        later(press.replace(Press { _listener: Some(up), ..Press::default() }));
    });
    let on_pointer_down = move |event: PointerEvent| {
        if event.button() != 0 {
            return;
        }
        event.stop_propagation();
        if press.with(|press| press.pointer.is_some()) {
            return;
        }
        let button: HtmlElement = event.current();
        let id = event.pointer_id();
        // One that is disabled keeps this, as no click follows.
        let _ = button.style().set_property("user-select", "none");
        if is_disabled {
            return;
        }
        let _ = event.target_element().map(|target| target.release_pointer_capture(id));
        pressed.set(true);
        let up = Listener::new(&dom::document(), "pointerup", with!((button) move |event: web::PointerEvent| {
            let target = event.target().and_then(|target| target.dyn_into::<web::Node>().ok());
            if event.pointer_id() != id || event.button() != 0 {
                return;
            }
            if !button.contains(target.as_ref()) {
                end();
                return;
            }
            // Some browsers send no click when the button has moved meanwhile.
            let click = Timer::after(80, with!((button) move || {
                if press.with(|press| press.pointer.is_some()) {
                    focus_without_scrolling(&button);
                    button.click();
                }
            }));
            press.update(|press| press.timer = Some(click));
        }));
        later(press.replace(Press { pointer: Some(id), target: Some(button), _listener: Some(up), timer: None }));
    };
    let on_click = move |event: MouseEvent| {
        if event.button() != 0 {
            return;
        }
        event.stop_propagation();
        let by_pointer = press.with(|press| press.pointer.is_some());
        if !is_disabled && (by_pointer || is_virtual_click(&event)) {
            end();
            on_press.call(());
        }
    };
    let over = move |is_over: bool| {
        move |event: PointerEvent| {
            if press.with(|press| press.pointer == Some(event.pointer_id())) {
                pressed.set(is_over);
            }
        }
    };
    let attrs = Attrs::new()
        .set("data-react-aria-pressable", "true")
        .on("keydown", on_key_down)
        .on("pointerdown", on_pointer_down)
        .on("mousedown", |event: MouseEvent| {
            if event.button() == 0 {
                event.stop_propagation();
            }
        })
        .on("pointerenter", over(true))
        .on("pointerleave", over(false))
        .on("pointercancel", move |_: PointerEvent| end())
        .on("dragstart", move |_: DragEvent| end())
        .on("click", on_click);
    (pressed.get(), attrs)
}
