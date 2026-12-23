// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useHover.ts

use crate::utils::later;
use crate::utils::window_focus_interaction_guard::{can_use_window_focused_hover_controls, on_window_hover_controls_change};
use view::prelude::*;
use view::web::{Element, Event};

#[derive(Clone, Copy)]
struct Hover {
    hovering: State<bool>,
    node: Ref<Option<Element>>,
    listeners: Ref<Option<[Listener; 2]>>,
    timer: Ref<Option<Timer>>,
    delay_ms: i32,
}

impl Hover {
    fn is_over(self) -> bool {
        can_use_window_focused_hover_controls()
            && self.node.get().is_some_and(|node| node.matches(":hover").unwrap_or(false))
    }
    fn wait(self) {
        self.timer.set(Some(Timer::after(self.delay_ms, move || {
            if self.is_over() {
                self.hovering.set(true);
            }
        })));
    }
    fn enter(self) {
        self.timer.set(None);
        if can_use_window_focused_hover_controls() { self.wait() } else { self.hovering.set(false) }
    }
    fn leave(self) {
        self.timer.set(None);
        self.hovering.set(false);
    }
    fn window_focus_changed(self) {
        self.timer.set(None);
        if self.is_over() { self.wait() } else { self.hovering.set(false) }
    }
    fn attach(self, node: Option<Element>) {
        if self.node.get() == node {
            return;
        }
        later(self.listeners.take());
        self.leave();
        self.node.set(node.clone());
        if let Some(node) = node {
            self.listeners.set(Some([
                Listener::new(&node, "mouseenter", move |_: Event| self.enter()),
                Listener::new(&node, "mouseleave", move |_: Event| self.leave()),
            ]));
            if node.matches(":hover").unwrap_or(false) {
                self.enter();
            }
        }
    }
}

/// `let (hover_ref, is_hovering) = use_hover(0); <div ref={hover_ref}>`. Not while the window is in the background.
pub fn use_hover(delay_ms: i32) -> (Callback<Option<Element>>, bool) {
    let hover = Hover {
        hovering: use_state(|| false),
        node: use_ref(|| None),
        listeners: use_ref(|| None),
        timer: use_ref(|| None),
        delay_ms,
    };
    use_effect(delay_ms, move || {
        let changed = on_window_hover_controls_change(move || hover.window_focus_changed());
        let blurred = Listener::new(&dom::window(), "blur", move |_: Event| hover.window_focus_changed());
        move || {
            drop((changed, blurred));
            hover.timer.set(None);
        }
    });
    let attach = use_callback(delay_ms, move |node| hover.attach(node));
    (attach, hover.hovering.get())
}
