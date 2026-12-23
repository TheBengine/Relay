// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/window/hooks/useWindowEventListeners.ts

use super::window::window;
use std::cell::Cell;
use ui_base::utils::window_focus_interaction_guard::WindowFocusInteractionGuard;
use std::rc::Rc;
use view::prelude::*;

fn has_focus() -> bool {
    dom::document().has_focus().unwrap_or(false)
}

const THROTTLE_INTERVAL: f64 = 2_000.0;

/// `WindowCommands.focused`
fn focused(focused: bool) {
    window().set_focused(focused);
    state::guild_read_state().handle_window_focused();
    if focused {
        state::presence::idle::idle().record_activity();
    }
}

pub fn use_window_event_listeners() {
    use_effect((), || {
        let (page, document) = (dom::window(), dom::document());
        let guard = Rc::new(WindowFocusInteractionGuard::new(&page));
        guard.set_focused(has_focus());
        let sync_visible = || window().set_visible(!dom::document().hidden());
        focused(has_focus());
        sync_visible();
        window().update_size();
        // `useActivityRecorder`
        let last_activity = Rc::new(Cell::new(0.0));
        let record = move |force: bool| {
            let now = base::time::now();
            if force || now - last_activity.get() > THROTTLE_INTERVAL {
                last_activity.set(now);
                state::presence::idle::idle().record_activity();
            }
        };
        let active_at = |name: &'static str, force: bool| {
            Listener::with(&page, name, Listen::PASSIVE, with!((record) move |_: web::Event| record(force)))
        };
        let mut activity: Vec<Listener> =
            ["keydown", "input", "pointermove", "wheel"].into_iter().map(|name| active_at(name, false)).collect();
        activity.extend(["mousedown", "touchstart"].map(|name| active_at(name, true)));
        let focus = with!((guard, record) move |_: web::Event| {
            guard.set_focused(true);
            focused(true);
            record(true);
        });
        let blur = with!((guard) move |_: web::Event| {
            if !has_focus() {
                guard.set_focused(false);
                focused(false);
            }
        });
        let active = Listen { capture: false, passive: Some(false), once: false };
        let prevent_pinch_zoom = |event: web::TouchEvent| {
            if event.touches().length() > 1 {
                event.prevent_default();
            }
        };
        activity.extend([
            Listener::new(&page, "focus", focus),
            Listener::new(&page, "blur", blur),
            Listener::new(&page, "resize", |_: web::Event| window().update_size()),
            Listener::new(&document, "visibilitychange", move |_: web::Event| sync_visible()),
            Listener::with(&document, "touchstart", active, prevent_pinch_zoom),
            Listener::with(&document, "touchmove", active, prevent_pinch_zoom),
        ]);
        activity
    });
}
