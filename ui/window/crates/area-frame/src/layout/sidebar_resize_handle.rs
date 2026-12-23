// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/SidebarResizeHandle.tsx

use ui_base::state::sidebar_width::{
    clamp_sidebar_width as clamp_width, sidebar_width, SIDEBAR_WIDTH_DEFAULT, SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN,
};
use base::tr;
use css::SidebarResizeHandle as styles;
use std::cell::Cell;
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use ui_base::utils::app_zoom::app_rem_scale;
use ui_base::utils::later;
use view::prelude::*;

const RESIZING_CLASS: &str = "sidebar-resizing";
const KEYBOARD_STEP: f64 = 12.0;
const KEYBOARD_STEP_LARGE: f64 = 48.0;

struct DragState {
    pointer_id: i32,
    start_x: f64,
    direction: f64,
    start_width: f64,
    latest: Cell<f64>,
    zoom: f64,
    handle: web::Element,
    listeners: Cell<Vec<Listener>>,
}

fn resolve_zoom_factor() -> f64 {
    let zoom_factor = app_rem_scale();
    if zoom_factor.is_finite() && zoom_factor > 0.0 { zoom_factor } else { 1.0 }
}
fn growth_direction() -> f64 {
    let root = dom::document().document_element();
    if root.is_some_and(|root| root.unchecked_ref::<HtmlElement>().dir() == "rtl") { -1.0 } else { 1.0 }
}
fn resolve_sidebar_width() -> f64 {
    sidebar_width().width().unwrap_or(SIDEBAR_WIDTH_DEFAULT)
}

fn measure_sidebar_width(handle: &web::Element) -> f64 {
    let Some(frame) = handle.parent_element() else { return resolve_sidebar_width() };
    let handle_rect = handle.get_bounding_client_rect();
    let frame_rect = frame.get_bounding_client_rect();
    let handle_center = handle_rect.left() + handle_rect.width() / 2.0;
    let measured =
        if growth_direction() == 1.0 { handle_center - frame_rect.left() } else { frame_rect.right() - handle_center };
    if !measured.is_finite() || measured <= 0.0 {
        return resolve_sidebar_width();
    }
    clamp_width(measured / resolve_zoom_factor())
}

fn set_resizing(resizing: bool) {
    if let Some(root) = dom::document().document_element() {
        let _ = root.class_list().toggle_with_force(RESIZING_CLASS, resizing);
    }
}

#[component]
pub fn SidebarResizeHandle() -> Node {
    let drag = use_ref(|| None::<Rc<DragState>>);
    let handle_ref = use_ref(|| None::<HtmlElement>);
    let configured_width = resolve_sidebar_width();
    let aria_value_now = use_state(|| configured_width);

    let finalize_drag = move |persist_width: bool| {
        let Some(state) = drag.take() else { return };
        // This may run inside one of them.
        later(state.listeners.take());
        set_resizing(false);
        if state.handle.has_pointer_capture(state.pointer_id) {
            let _ = state.handle.release_pointer_capture(state.pointer_id);
        }
        if persist_width {
            sidebar_width().set_width(state.latest.get(), true);
        }
    };
    let is_dragging = move |pointer_id: i32| drag.with(|state| state.as_ref().is_some_and(|state| state.pointer_id == pointer_id));

    use_effect((), move || move || finalize_drag(false));
    use_effect(configured_width.to_bits(), move || {
        let Some(handle) = handle_ref.get() else { return };
        if drag.with(Option::is_none) {
            aria_value_now.set(measure_sidebar_width(&handle));
        }
    });

    let on_pointer_down = move |event: PointerEvent| {
        if !event.is_primary() || event.button() != 0 {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if drag.with(Option::is_some) {
            return;
        }
        let handle = event.current_target();
        let start_width = measure_sidebar_width(&handle);
        let state = Rc::new(DragState {
            pointer_id: event.pointer_id(),
            start_x: dom::client_x(&event),
            direction: growth_direction(),
            start_width,
            latest: Cell::new(start_width),
            zoom: resolve_zoom_factor(),
            handle: handle.clone(),
            listeners: Cell::default(),
        });
        let moved = move |event: web::PointerEvent| {
            let Some(state) = drag.get().filter(|state| state.pointer_id == event.pointer_id()) else { return };
            event.prevent_default();
            let next = clamp_width(state.start_width + state.direction * (dom::client_x(&event) - state.start_x) / state.zoom);
            state.latest.set(next);
            sidebar_width().set_width(next, false);
            aria_value_now.set(next);
        };
        let ended = move |event: web::PointerEvent| {
            if is_dragging(event.pointer_id()) {
                event.prevent_default();
                finalize_drag(true);
            }
        };
        let document = dom::document();
        let how = Listen { capture: true, passive: Some(false), once: false };
        state.listeners.set(vec![
            Listener::with(&document, "pointermove", how, moved),
            Listener::with(&document, "pointerup", how, ended),
            Listener::with(&document, "pointercancel", how, ended),
            Listener::new(&dom::window(), "blur", move |_: web::FocusEvent| finalize_drag(true)),
        ]);
        drag.set(Some(state));
        set_resizing(true);
        if handle.set_pointer_capture(event.pointer_id()).is_err() {
            finalize_drag(false);
            return;
        }
        aria_value_now.set(start_width);
    };
    let on_lost_pointer_capture = move |event: PointerEvent| {
        if is_dragging(event.pointer_id()) {
            finalize_drag(true);
        }
    };
    let on_pointer_move = move |event: PointerEvent| {
        if is_dragging(event.pointer_id()) {
            event.prevent_default();
            event.stop_propagation();
        }
    };
    let on_pointer_cancel = move |event: PointerEvent| {
        if is_dragging(event.pointer_id()) {
            event.prevent_default();
            event.stop_propagation();
            finalize_drag(true);
        }
    };
    let on_key_down = move |event: KeyboardEvent| {
        let key = event.key();
        if matches!(key.as_str(), "Enter" | "Backspace" | "Delete") {
            event.prevent_default();
            event.stop_propagation();
            sidebar_width().reset();
            aria_value_now.set(SIDEBAR_WIDTH_DEFAULT);
            return;
        }
        let base = || sidebar_width().width().unwrap_or_else(|| measure_sidebar_width(&event.current_target()));
        let growth = if event.shift_key() { KEYBOARD_STEP_LARGE } else { KEYBOARD_STEP } * growth_direction();
        let next = match key.as_str() {
            "ArrowLeft" => base() - growth,
            "ArrowRight" => base() + growth,
            "Home" => SIDEBAR_WIDTH_MIN,
            "End" => SIDEBAR_WIDTH_MAX,
            _ => return,
        };
        event.prevent_default();
        event.stop_propagation();
        aria_value_now.set(sidebar_width().set_width(next, true));
    };
    let on_double_click = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        sidebar_width().reset();
        aria_value_now.set(SIDEBAR_WIDTH_DEFAULT);
    };

    jsx! {
        <FocusRing offset={-2} data-flx="app.sidebar-resize-handle.focus-ring">
            <div ref={handle_ref} role="separator" tabIndex={0} aria-orientation="vertical" aria-label={tr!("Resize sidebar")}
                aria-valuemin={SIDEBAR_WIDTH_MIN} aria-valuemax={SIDEBAR_WIDTH_MAX} aria-valuenow={aria_value_now.get()}
                aria-keyshortcuts="ArrowLeft ArrowRight Home End Enter Backspace Delete" className={styles::handle}
                onPointerDown={on_pointer_down} onPointerMove={on_pointer_move} onPointerCancel={on_pointer_cancel}
                onLostPointerCapture={on_lost_pointer_capture} onDoubleClick={on_double_click} onKeyDown={on_key_down}
                data-flx="app.sidebar-resize-handle">
                <span className={styles::indicator} aria-hidden="true" data-flx="app.sidebar-resize-handle.indicator" />
            </div>
        </FocusRing>
    }
}
