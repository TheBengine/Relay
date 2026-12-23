// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useHover.ts (without its delay, which nothing here uses)

use ui_base::utils::window_focus_interaction_guard::{
    can_use_window_focused_hover_controls, on_window_hover_controls_change,
};
use view::prelude::*;

struct Hovered {
    element: web::Element,
    _listeners: [Listener; 2],
}

/// `let (hover_ref, is_hovering) = use_hover();`
pub fn use_hover() -> (Callback<Option<web::Element>>, bool) {
    let hovering = use_state(|| false);
    let node = use_ref(|| None::<Hovered>);
    let timer = use_ref(|| None::<Timer>);
    let is_over = move || node.with(|node| node.as_ref().is_some_and(|node| node.element.matches(":hover").unwrap_or(false)));
    let enter = move || {
        timer.set(None);
        if !can_use_window_focused_hover_controls() {
            hovering.set(false);
            return;
        }
        timer.set(Some(Timer::after(0, move || {
            if can_use_window_focused_hover_controls() && is_over() {
                hovering.set(true);
            }
        })));
    };
    let leave = move || {
        timer.set(None);
        hovering.set(false);
    };
    use_effect((), move || {
        let sync = move || if is_over() { enter() } else { leave() };
        let listeners = (
            on_window_hover_controls_change(sync),
            Listener::new(&dom::window(), "blur", move |_: web::Event| sync()),
        );
        (listeners, move || timer.set(None))
    });
    let hover_ref = use_callback((), move |element: Option<web::Element>| {
        if node.with(|node| node.as_ref().map(|node| &node.element) == element.as_ref()) {
            return;
        }
        leave();
        node.set(element.map(|element| Hovered {
            _listeners: [
                Listener::new(&element, "mouseenter", move |_: web::Event| enter()),
                Listener::new(&element, "mouseleave", move |_: web::Event| leave()),
            ],
            element,
        }));
        if is_over() {
            enter();
        }
    });
    (hover_ref, hovering.get())
}
