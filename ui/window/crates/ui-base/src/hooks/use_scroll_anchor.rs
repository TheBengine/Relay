// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useScrollAnchor.ts

use crate::hooks::swipe_velocity::now;
use crate::utils::later;
use view::prelude::*;
use view::web::Event;

const LIST_SCROLL_TOP_EPSILON_PX: f64 = 0.5;

fn find_scroll_container(element: &HtmlElement, selector: Option<&str>) -> Option<HtmlElement> {
    if let Some(selector) = selector {
        return element.closest(selector).ok()??.dyn_into().ok();
    }
    let body = dom::body();
    let mut current = element.parent_element();
    while let Some(parent) = current.filter(|parent| *parent != *body) {
        let style = dom::window().get_computed_style(&parent).ok().flatten();
        let overflow = style.and_then(|style| style.get_property_value("overflow-y").ok()).unwrap_or_default();
        if matches!(overflow.as_str(), "auto" | "scroll" | "overlay") && parent.scroll_height() > parent.client_height() {
            return parent.dyn_into().ok();
        }
        current = parent.parent_element();
    }
    None
}

struct Active {
    _listeners: Vec<Listener>,
    _frame: Option<Frame>,
}

/// Keeps an element where it is on the screen while something else opens or closes.
/// `ref={anchor.element}`, and `anchor.hold()` just before the change. `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub struct ScrollAnchor {
    pub element: Ref<Option<HtmlElement>>,
    active: Ref<Option<Active>>,
    container_selector: Option<&'static str>,
    duration_ms: f64,
}

/// `container_selector`: what scrolls; `None` looks for it. The source holds for 400 ms unless told otherwise.
pub fn use_scroll_anchor(container_selector: Option<&'static str>, duration_ms: f64) -> ScrollAnchor {
    let anchor = ScrollAnchor { element: use_ref(|| None), active: use_ref(|| None), container_selector, duration_ms };
    use_effect((), move || move || anchor.cancel());
    anchor
}

impl ScrollAnchor {
    fn cancel(self) {
        later(self.active.take());
    }

    fn top_in(self, container: &HtmlElement) -> Option<f64> {
        let top = self.element.get()?.get_bounding_client_rect().top();
        Some(top - container.get_bounding_client_rect().top())
    }

    pub fn hold(self) {
        let Some(element) = self.element.get() else { return };
        let Some(container) = find_scroll_container(&element, self.container_selector) else { return };
        let Some(target_top) = self.top_in(&container) else { return };
        self.cancel();
        let deadline = now() + self.duration_ms;
        let cancel = move |_: Event| self.cancel();
        let mut listeners: Vec<Listener> = ["wheel", "touchstart", "touchmove", "pointerdown"]
            .map(|kind| Listener::with(&container, kind, Listen::PASSIVE, cancel))
            .into();
        listeners.push(Listener::with(&dom::window(), "keydown", Listen::CAPTURE, cancel));
        let frame = Frame::each(move |_| {
            // Called off earlier in this very frame.
            if self.active.with(Option::is_none) {
                return false;
            }
            if let Some(top) = self.top_in(&container) {
                let delta = top - target_top;
                if delta.abs() > LIST_SCROLL_TOP_EPSILON_PX {
                    dom::set_scroll_top(&container, dom::scroll_top(&container) + delta);
                }
                if now() < deadline {
                    return true;
                }
            }
            self.cancel();
            false
        });
        self.active.set(Some(Active { _listeners: listeners, _frame: Some(frame) }));
    }
}
