// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/window/hooks/useWindowEventListeners.ts
// (activity of the user, for "away", is recorded by the owner of the status)

use super::window::window;
use ui_base::utils::window_focus_interaction_guard::WindowFocusInteractionGuard;
use std::rc::Rc;
use view::prelude::*;

fn has_focus() -> bool {
    dom::document().has_focus().unwrap_or(false)
}

pub fn use_window_event_listeners() {
    use_effect((), || {
        let (page, document) = (dom::window(), dom::document());
        let guard = Rc::new(WindowFocusInteractionGuard::with_focus(&page, has_focus()));
        let sync_visible = || window().set_visible(!dom::document().hidden());
        guard.set_focused(has_focus());
        window().set_focused(has_focus());
        sync_visible();
        window().update_size();
        let focus = with!((guard) move |_: web::Event| {
            guard.set_focused(true);
            window().set_focused(true);
        });
        let blur = with!((guard) move |_: web::Event| {
            if !has_focus() {
                guard.set_focused(false);
                window().set_focused(false);
            }
        });
        let active = Listen { capture: false, passive: Some(false), once: false };
        let prevent_pinch_zoom = |event: web::TouchEvent| {
            if event.touches().length() > 1 {
                event.prevent_default();
            }
        };
        vec![
            Listener::new(&page, "focus", focus),
            Listener::new(&page, "blur", blur),
            Listener::new(&page, "resize", |_: web::Event| window().update_size()),
            Listener::new(&document, "visibilitychange", move |_: web::Event| sync_visible()),
            Listener::with(&document, "touchstart", active, prevent_pinch_zoom),
            Listener::with(&document, "touchmove", active, prevent_pinch_zoom),
        ]
    });
}
