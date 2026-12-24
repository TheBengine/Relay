// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/slider with one thumb, from left to right.

use super::slider_math::clamp;
use view::prelude::*;
use view::web::{CssStyleDeclaration, Element, HtmlInputElement};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reason {
    TrackPress,
    Drag,
    Keyboard,
    InputChange,
}

pub(super) struct Options {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub large_step: f64,
    pub vertical: bool,
    pub disabled: bool,
    pub on_value_change: Callback<(f64, Reason)>,
    pub on_value_committed: Callback<(f64, Reason)>,
}

/// What the parts of a slider are given. The thumb holds `<input {..input} />`.
pub(super) struct BaseSlider {
    pub root: Attrs,
    pub control: Attrs,
    pub track: Attrs,
    pub indicator: Attrs,
    pub thumb: Attrs,
    pub input: Attrs,
    pub input_element: Ref<Option<HtmlInputElement>>,
}

/// Pointer events after this many moves count as a drag.
const INTENTIONAL_DRAG_COUNT_THRESHOLD: u32 = 2;

fn decimal_precision(number: f64) -> usize {
    // The shortest text that reads back as this number.
    number.to_string().split_once('.').map_or(0, |(_, decimals)| decimals.len())
}
fn to_fixed(number: f64, precision: usize) -> f64 {
    format!("{number:.precision$}").parse().unwrap_or(number)
}
fn round_value_to_step(value: f64, step: f64, min: f64) -> f64 {
    let nearest = ((value - min) / step + 0.5).floor() * step + min;
    to_fixed(nearest, decimal_precision(step).max(decimal_precision(min)))
}

fn middle(element: &Element, vertical: bool) -> f64 {
    let rect = element.get_bounding_client_rect();
    if vertical { (rect.top() + rect.bottom()) / 2.0 } else { (rect.left() + rect.right()) / 2.0 }
}

pub(super) fn focus(input: &HtmlInputElement, visible: Option<bool>) {
    let options = web::FocusOptions::new();
    options.set_prevent_scroll(true);
    if let Some(visible) = visible {
        let _ = js_sys::Reflect::set(&options, &"focusVisible".into(), &visible.into());
    }
    let _ = input.focus_with_options(&options);
}

/// Border and padding at the start and at the end of the way.
fn control_offset(control: &Element, vertical: bool) -> (f64, f64) {
    let style: Option<CssStyleDeclaration> = dom::window().get_computed_style(control).ok().flatten();
    let side = |side: &str| {
        let size = |name: String| {
            let text = style.as_ref()?.get_property_value(&name).ok()?;
            text.trim_end_matches("px").parse::<f64>().ok()
        };
        size(format!("border-{side}-width")).unwrap_or(0.0) + size(format!("padding-{side}")).unwrap_or(0.0)
    };
    if vertical { (side("top"), side("bottom")) } else { (side("inline-start"), side("inline-end")) }
}

/// A press that goes on. Dropping the listeners inside their own call would free what is running,
/// so `gesture` tells the old ones that they are over.
#[derive(Clone, Copy)]
struct Press {
    gesture: Ref<u32>,
    listeners: Ref<Vec<Listener>>,
    touch_id: Ref<Option<i32>>,
    moves: Ref<u32>,
    /// From the middle of the thumb to the pointer, if the thumb itself was pressed.
    thumb_offset: Ref<Option<f64>>,
    is_pressed: Ref<bool>,
    value: Ref<Option<f64>>,
    started_by_pointer: Ref<bool>,
}

impl Press {
    fn stop(self) {
        self.gesture.update(|gesture| *gesture += 1);
        let old = self.listeners.replace(Vec::new());
        if !old.is_empty() {
            view::set_timeout(0, move || drop(old));
        }
        self.touch_id.set(None);
        self.value.set(None);
        self.started_by_pointer.set(false);
    }
    fn listen(self, kind: &'static str, run: Callback<web::Event>) {
        let gesture = self.gesture.get();
        let listener = Listener::with(&dom::document(), kind, view::Listen::PASSIVE, move |e: web::Event| {
            if self.gesture.get() == gesture {
                run.call(e)
            }
        });
        self.listeners.update(|listeners| listeners.push(listener));
    }
    fn finger(self, e: &web::Event) -> Option<(f64, f64)> {
        if let (Some(id), Some(e)) = (self.touch_id.get(), e.dyn_ref::<web::TouchEvent>()) {
            let touches = e.changed_touches();
            let touch = (0..touches.length()).filter_map(|at| touches.get(at)).find(|touch| touch.identifier() == id)?;
            return Some((f64::from(touch.client_x()), f64::from(touch.client_y())));
        }
        position(e)
    }
}

/// With the fractions that `web_sys` cuts off.
pub(crate) fn position(e: &web::Event) -> Option<(f64, f64)> {
    let read = |name: &str| js_sys::Reflect::get(e, &name.into()).ok()?.as_f64();
    Some((read("clientX")?, read("clientY")?))
}

pub(super) fn use_base_slider(options: Options) -> BaseSlider {
    let Options { value: given, min, max, step, large_step, vertical, disabled, on_value_change, on_value_committed } = options;
    let value = clamp(given, min, max);
    let root = use_ref(|| None::<Element>);
    let control = use_state(|| None::<Element>);
    let thumb = use_ref(|| None::<Element>);
    let input = use_ref(|| None::<HtmlInputElement>);
    let is_active = use_state(|| false);
    let is_dragging = use_state(|| false);
    let is_restoring_focus = use_ref(|| false);
    let last_reason = use_ref(|| None::<Reason>);
    let press = Press {
        gesture: use_ref(|| 0),
        listeners: use_ref(Vec::new),
        touch_id: use_ref(|| None),
        moves: use_ref(|| 0),
        thumb_offset: use_ref(|| None),
        is_pressed: use_ref(|| false),
        value: use_ref(|| None),
        started_by_pointer: use_ref(|| false),
    };
    let focus_frame = use_ref(|| None::<Frame>);

    let set_value = use_latest(move |(next, reason): (f64, Reason)| {
        if next.is_nan() || next == given {
            return false;
        }
        on_value_change.call((next, reason));
        last_reason.set(Some(reason));
        true
    });
    let input_change = with!((set_value, on_value_committed) move |next: f64, reason: Reason| {
        let next = clamp(next, min, max);
        if set_value.call((next, reason)) {
            on_value_committed.call((next, reason));
        }
    });

    // ---- pressing and dragging ----

    let value_at = move |(x, y): (f64, f64)| {
        let control = rx::untracked(|| control.get())?;
        if !press.is_pressed.get() {
            return None;
        }
        let rect = control.get_bounding_client_rect();
        let (start, end) = control_offset(&control, vertical);
        let offset = press.thumb_offset.get().unwrap_or(0.0);
        let (size, along) = if vertical {
            (rect.height(), rect.bottom() - (y - offset) - end)
        } else {
            (rect.width(), x - offset - rect.left() - start)
        };
        let part = clamp(along / (size - start - end), 0.0, 1.0);
        Some(clamp(round_value_to_step((max - min) * part + min, step, min), min, max))
    };
    let set_from_pointer = with!((set_value) move |next: f64, reason: Reason| {
        if set_value.call((next, reason)) {
            press.value.set(Some(next));
        }
    });
    let end = use_latest(move |e: web::Event| {
        if press.finger(&e).is_none() {
            return;
        }
        is_active.set(false);
        is_dragging.set(false);
        press.thumb_offset.set(None);
        if let (Some(value), Some(reason)) = (press.value.get(), last_reason.get()) {
            on_value_committed.call((value, reason));
        }
        if let (Some(e), Some(control)) = (e.dyn_ref::<web::PointerEvent>(), control.get()) {
            if control.has_pointer_capture(e.pointer_id()) {
                let _ = control.release_pointer_capture(e.pointer_id());
            }
        }
        press.is_pressed.set(false);
        press.stop();
    });
    let cancel = with!((end) move |e: web::Event| {
        // The browser cancels a pointer that begins to scroll; the touch goes on.
        if press.touch_id.get().is_none() {
            end.call(e)
        }
    });
    let moved = use_latest(with!((end, set_from_pointer) move |e: web::Event| {
        let Some(finger) = press.finger(&e) else { return };
        press.moves.update(|moves| *moves += 1);
        if e.dyn_ref::<web::PointerEvent>().is_some_and(|pointer| e.type_() == "pointermove" && pointer.buttons() == 0) {
            return end.call(e);
        }
        let Some(next) = value_at(finger) else { return };
        if press.moves.get() > INTENTIONAL_DRAG_COUNT_THRESHOLD {
            is_dragging.set(true);
        }
        set_from_pointer(next, Reason::Drag);
    }));
    let is_thumb_disabled = move || input.get().is_some_and(|input| input.disabled());
    let touch_start = use_latest(with!((end, moved, set_from_pointer) move |e: web::TouchEvent| {
        let started_by_pointer = press.started_by_pointer.replace(false);
        if disabled {
            return;
        }
        let Some(touch) = e.changed_touches().get(0) else { return };
        press.touch_id.set(Some(touch.identifier()));
        if !started_by_pointer {
            press.value.set(None);
            press.is_pressed.set(!is_thumb_disabled());
            let Some(next) = value_at((f64::from(touch.client_x()), f64::from(touch.client_y()))) else { return };
            if let Some(input) = input.get() {
                focus(&input, Some(false));
            }
            set_from_pointer(next, Reason::TrackPress);
            press.moves.set(0);
        }
        press.listen("touchmove", moved.clone());
        press.listen("touchend", end.clone());
        press.listen("touchcancel", end.clone());
    }));
    use_effect(control.get(), move || {
        let touch = control.get().map(|control| Listener::with(&control, "touchstart", view::Listen::PASSIVE, move |e: web::TouchEvent| touch_start.call(e)));
        (touch, move || {
            focus_frame.set(None);
            press.stop();
        })
    });
    use_effect(disabled, move || {
        if disabled {
            press.stop();
        }
    });
    use_layout_effect((is_active.get(), disabled), move || {
        if !disabled {
            return;
        }
        let active = dom::document().active_element().filter(|active| root.get().is_some_and(|root| root.contains(Some(active))));
        if let Some(active) = active.and_then(|active| active.dyn_into::<HtmlElement>().ok()) {
            let _ = active.blur();
        }
        is_active.set(false);
    });
    let control_down = move |e: PointerEvent| {
        press.started_by_pointer.set(false);
        let (Some(control), Some(finger)) = (control.get(), position(&e)) else { return };
        if disabled || e.default_prevented() || e.button() != 0 {
            return;
        }
        press.value.set(None);
        // A disabled thumb is not the closest one: nothing is pressed then.
        if !press.is_pressed.get() {
            press.is_pressed.set(!is_thumb_disabled());
        }
        let Some(next) = value_at(finger) else { return };
        let active = dom::document().active_element();
        if thumb.get().is_some_and(|thumb| thumb.contains(active.as_deref())) {
            e.prevent_default();
        } else {
            focus_frame.set(Some(Frame::next(move |_| {
                if let Some(input) = input.get() {
                    focus(&input, Some(false));
                }
            })));
        }
        is_dragging.set(true);
        if press.thumb_offset.get().is_none() {
            set_from_pointer(next, Reason::TrackPress);
        }
        if e.pointer_id() != 0 {
            let _ = control.set_pointer_capture(e.pointer_id());
        }
        press.moves.set(0);
        press.started_by_pointer.set(matches!(e.pointer_type().as_str(), "touch" | "pen"));
        press.listen("pointermove", moved.clone());
        press.listen("pointerup", end.clone());
        press.listen("pointercancel", Callback::new(cancel.clone()));
    };
    let thumb_down = move |e: PointerEvent| {
        if disabled {
            return;
        }
        press.is_pressed.set(true);
        if let Some((x, y)) = position(&e) {
            press.thumb_offset.set(Some(if vertical { y } else { x } - middle(&e.current_target(), vertical)));
        }
    };

    // ---- keys ----

    let key_change = input_change.clone();
    let key_down = move |e: KeyboardEvent| {
        if e.default_prevented() {
            return;
        }
        let key = e.key();
        if matches!(key.as_str(), "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Home" | "End") {
            e.stop_propagation();
        }
        let usual = if e.shift_key() { large_step } else { step };
        let by = |increment: f64, direction: f64| {
            let from = round_value_to_step(value, step, min);
            let precision = decimal_precision(from).max(decimal_precision(increment)).max(decimal_precision(min));
            clamp(to_fixed(from + increment * direction, precision), min, max)
        };
        let next = match key.as_str() {
            "ArrowUp" | "ArrowRight" => by(usual, 1.0),
            "ArrowDown" | "ArrowLeft" => by(usual, -1.0),
            "PageUp" => by(large_step, 1.0),
            "PageDown" => by(large_step, -1.0),
            "End" => max,
            "Home" => min,
            _ => return,
        };
        let input: HtmlInputElement = e.current();
        if !input.matches(":focus-visible").unwrap_or(true) {
            // Shows the focus of a field that was clicked before.
            is_restoring_focus.set(true);
            let _ = input.blur();
            focus(&input, Some(true));
        }
        key_change(next, Reason::Keyboard);
        e.prevent_default();
    };

    // ---- attributes ----

    let percent = Str::from(format!("{}%", (value - min) * 100.0 / (max - min)));
    let state = || {
        Attrs::new()
            .set("data-orientation", if vertical { "vertical" } else { "horizontal" })
            .set("data-disabled", disabled.then_some(""))
            .set("data-dragging", is_dragging.get().then_some(""))
    };
    let (root_id, thumb_id, input_id) = (use_id(), use_id(), use_id());
    let set_control = use_callback((), move |element: Option<Element>| control.set(element));
    let thumb_style = if vertical {
        style! { "position" => "absolute", "bottom" => percent.clone(), "left" => "50%", "translate" => "-50% 50%" }
    } else {
        style! { "position" => "absolute", "inset-inline-start" => percent.clone(), "top" => "50%", "translate" => "-50% -50%" }
    };
    let indicator_style = if vertical {
        style! { "position" => "absolute", "width" => "inherit", "bottom" => "0", "height" => percent }
    } else {
        style! { "position" => "relative", "height" => "inherit", "inset-inline-start" => "0", "width" => percent }
    };
    BaseSlider {
        root: state().set("id", format!("base-ui-{root_id}")).set("role", "group").refer(root),
        control: state().refer(set_control).on("pointerdown", control_down),
        track: state().set("style", style! { "position" => "relative" }),
        indicator: state().set("style", indicator_style),
        thumb: state()
            .set("data-index", 0)
            .set("id", format!("base-ui-{thumb_id}"))
            .set("style", thumb_style.with("z-index", is_active.get().then_some("1")))
            .refer(thumb)
            .on("pointerdown", thumb_down),
        input: Attrs::new()
            .refer(input)
            .set("aria-orientation", if vertical { "vertical" } else { "horizontal" })
            .set("aria-valuenow", value)
            .set("disabled", disabled)
            .set("id", format!("base-ui-{input_id}"))
            .set("max", max)
            .set("min", min)
            .set("step", step)
            .set("type", "range")
            .set("value", value)
            .set("style", style! {
                "clip-path" => "inset(50%)", "overflow" => "hidden", "white-space" => "nowrap", "border" => "0", "padding" => "0",
                "margin" => "0", "position" => "fixed", "top" => "0", "left" => "0", "width" => "100%", "height" => "100%",
                "writing-mode" => vertical.then_some("vertical-lr"),
            })
            .on("change", move |e: AnyEvent| {
                input_change(e.value().parse().unwrap_or(f64::NAN), Reason::InputChange);
            })
            .on("focusin", move |e: FocusEvent| {
                is_active.set(true);
                if is_restoring_focus.replace(false) {
                    e.stop_propagation();
                }
            })
            .on("focusout", move |e: FocusEvent| {
                if is_restoring_focus.get() {
                    e.stop_propagation();
                } else {
                    is_active.set(false);
                }
            })
            .on("keydown", key_down),
        input_element: input,
    }
}
