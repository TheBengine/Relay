// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/SidebarResizeHandle.tsx

use super::resizable_pane_size::usable_zoom_factor;
use crate::focus_ring::FocusRing;
use crate::state::sidebar_width::{
    clamp_sidebar_width, sidebar_width, SIDEBAR_WIDTH_DEFAULT, SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN,
};
use crate::utils::client_point::client_point;
use crate::utils::later::later;
use base::tr;
use css::SidebarResizeHandle as styles;
use view::prelude::*;
use view::web::{Document, Element};

const RESIZING_CLASS: &str = "sidebar-resizing";
const KEYBOARD_STEP: f64 = 12.0;
const KEYBOARD_STEP_LARGE: f64 = 48.0;

struct Drag {
    pointer_id: i32,
    start_x: f64,
    direction: f64,
    start_width: f64,
    latest: f64,
    zoom: f64,
    handle: Element,
    root: Option<Element>,
    listeners: Vec<Listener>,
}

fn owner(handle: &Element) -> Document {
    handle.owner_document().unwrap_or_else(dom::document)
}

fn growth_direction(document: &Document) -> f64 {
    let root = document.document_element();
    let is_rtl = root.and_then(|root| root.get_attribute("dir")).is_some_and(|dir| dir.eq_ignore_ascii_case("rtl"));
    if is_rtl { -1.0 } else { 1.0 }
}

fn configured_width() -> f64 {
    sidebar_width().width().unwrap_or(SIDEBAR_WIDTH_DEFAULT)
}

fn measure_sidebar_width(handle: &Element) -> f64 {
    let Some(frame) = handle.parent_element() else { return configured_width() };
    let (handle_rect, frame_rect) = (handle.get_bounding_client_rect(), frame.get_bounding_client_rect());
    let center = handle_rect.left() + handle_rect.width() / 2.0;
    let document = owner(handle);
    let measured =
        if growth_direction(&document) == 1.0 { center - frame_rect.left() } else { frame_rect.right() - center };
    if !measured.is_finite() || measured <= 0.0 {
        return configured_width();
    }
    clamp_sidebar_width(measured / usable_zoom_factor(&document))
}

/// The line between the list of channels and the messages.
#[component]
pub fn SidebarResizeHandle() -> Node {
    let drag = use_ref(|| None::<Drag>);
    let handle_ref = use_ref(|| None::<HtmlElement>);
    let configured = configured_width();
    let shown = use_state(|| configured);

    let finalize = move |persist: bool| {
        let Some(state) = drag.take() else { return };
        // One of them may be what called this.
        later(state.listeners);
        if let Some(root) = &state.root {
            let _ = root.class_list().remove_1(RESIZING_CLASS);
        }
        if state.handle.has_pointer_capture(state.pointer_id) {
            let _ = state.handle.release_pointer_capture(state.pointer_id);
        }
        if persist {
            sidebar_width().set_width(state.latest, true);
        }
    };
    let is_dragging = move |pointer_id: i32| drag.with(|drag| drag.as_ref().is_some_and(|d| d.pointer_id == pointer_id));

    use_effect((), move || move || finalize(false));
    use_effect(configured.to_bits(), move || {
        if let Some(handle) = handle_ref.get().filter(|_| drag.with(Option::is_none)) {
            shown.set(measure_sidebar_width(&handle));
        }
    });

    let on_pointer_down = move |e: PointerEvent| {
        if !e.is_primary() || e.button() != 0 {
            return;
        }
        if drag.with(Option::is_some) {
            e.prevent_default();
            e.stop_propagation();
            return;
        }
        let handle = e.current_target();
        let document = owner(&handle);
        let Some(window) = document.default_view() else { return };
        e.prevent_default();
        e.stop_propagation();
        let start_width = measure_sidebar_width(&handle);
        let active = Listen { capture: true, passive: Some(false), once: false };
        let moved = Listener::with(&document, "pointermove", active, move |e: web::PointerEvent| {
            let next = drag.update(|drag| {
                let drag = drag.as_mut().filter(|drag| drag.pointer_id == e.pointer_id())?;
                let by = drag.direction * (client_point(&e).0 - drag.start_x) / drag.zoom;
                drag.latest = clamp_sidebar_width(drag.start_width + by);
                Some(drag.latest)
            });
            if let Some(next) = next {
                e.prevent_default();
                sidebar_width().set_width(next, false);
                shown.set(next);
            }
        });
        let end = |kind| {
            Listener::with(&document, kind, active, move |e: web::PointerEvent| {
                if is_dragging(e.pointer_id()) {
                    e.prevent_default();
                    finalize(true);
                }
            })
        };
        let blur = Listener::new(&window, "blur", move |_: web::Event| finalize(true));
        let root = document.document_element();
        if let Some(root) = &root {
            let _ = root.class_list().add_1(RESIZING_CLASS);
        }
        drag.set(Some(Drag {
            pointer_id: e.pointer_id(),
            start_x: client_point(&e).0,
            direction: growth_direction(&document),
            start_width,
            latest: start_width,
            zoom: usable_zoom_factor(&document),
            handle: handle.clone(),
            root,
            listeners: vec![moved, end("pointerup"), end("pointercancel"), blur],
        }));
        if handle.set_pointer_capture(e.pointer_id()).is_err() {
            finalize(false);
            return;
        }
        shown.set(start_width);
    };
    let on_lost_pointer_capture = move |e: PointerEvent| {
        if is_dragging(e.pointer_id()) {
            finalize(true);
        }
    };
    let on_pointer_move = move |e: PointerEvent| {
        if is_dragging(e.pointer_id()) {
            e.prevent_default();
            e.stop_propagation();
        }
    };
    let on_pointer_cancel = move |e: PointerEvent| {
        if is_dragging(e.pointer_id()) {
            e.prevent_default();
            e.stop_propagation();
            finalize(true);
        }
    };
    let reset = move || {
        sidebar_width().reset();
        shown.set(SIDEBAR_WIDTH_DEFAULT);
    };
    let on_key_down = move |e: KeyboardEvent| {
        let key = e.key();
        if matches!(key.as_str(), "Enter" | "Backspace" | "Delete") {
            e.prevent_default();
            e.stop_propagation();
            return reset();
        }
        let handle = e.current_target();
        let step = if e.shift_key() { KEYBOARD_STEP_LARGE } else { KEYBOARD_STEP };
        let base = || sidebar_width().width().unwrap_or_else(|| measure_sidebar_width(&handle));
        let growth = step * growth_direction(&owner(&handle));
        let next = match key.as_str() {
            "ArrowLeft" => base() - growth,
            "ArrowRight" => base() + growth,
            "Home" => SIDEBAR_WIDTH_MIN,
            "End" => SIDEBAR_WIDTH_MAX,
            _ => return,
        };
        e.prevent_default();
        e.stop_propagation();
        shown.set(sidebar_width().set_width(next, true));
    };
    let on_double_click = move |e: MouseEvent| {
        e.prevent_default();
        e.stop_propagation();
        reset();
    };
    jsx! {
        <FocusRing offset={-2} data-flx="app.sidebar-resize-handle.focus-ring">
            <div ref={handle_ref} role="separator" tabIndex={0} aria-orientation="vertical"
                aria-label={tr!("Resize sidebar")} aria-valuemin={SIDEBAR_WIDTH_MIN} aria-valuemax={SIDEBAR_WIDTH_MAX}
                aria-valuenow={shown.get()} aria-keyshortcuts="ArrowLeft ArrowRight Home End Enter Backspace Delete"
                className={styles::handle} onPointerDown={on_pointer_down} onPointerMove={on_pointer_move}
                onPointerCancel={on_pointer_cancel} onLostPointerCapture={on_lost_pointer_capture}
                onDoubleClick={on_double_click} onKeyDown={on_key_down} data-flx="app.sidebar-resize-handle">
                <span className={styles::indicator} aria-hidden={true} data-flx="app.sidebar-resize-handle.indicator" />
            </div>
        </FocusRing>
    }
}
