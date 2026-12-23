// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (wheel while dragging, remembered place)

use crate::awaiting::rail::{guild_list_scroll_top, update_guild_list_scroll};
use ui::scroller::ScrollerHandle;
use ui::utils::later;
use view::prelude::*;
use view::web::{Node as WebNode, WheelEvent as WebWheelEvent};

const WHEEL_LINE_HEIGHT_PX: f64 = 16.0;
const GUILD_LIST_SCROLL_PERSIST_IDLE_MS: i32 = 150;

fn wheel_scroll_delta_y(event: &WebWheelEvent, viewport_height: f64) -> f64 {
    match event.delta_mode() {
        WebWheelEvent::DOM_DELTA_LINE => event.delta_y() * WHEEL_LINE_HEIGHT_PX,
        WebWheelEvent::DOM_DELTA_PAGE => event.delta_y() * viewport_height,
        _ => event.delta_y(),
    }
}

/// The dragged picture can lie between the pointer and the list.
fn is_wheel_event_over_element(event: &WebWheelEvent, element: &HtmlElement) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<WebNode>().ok());
    if element.contains(target.as_ref()) && target.is_some() {
        return true;
    }
    let point = dom::document().element_from_point(event.client_x() as f32, event.client_y() as f32);
    point.is_some_and(|point| element.contains(Some(&point)))
}

/// Answers whether it moved.
fn scroll_by_wheel(scroller: ScrollerHandle, event: &WebWheelEvent) -> bool {
    let Some(node) = scroller.viewport() else { return false };
    let max_scroll_top = f64::from(node.scroll_height() - node.client_height()).max(0.0);
    let scroll_top = dom::scroll_top(&node);
    let next = (scroll_top + wheel_scroll_delta_y(event, node.client_height().into())).max(0.0).min(max_scroll_top);
    if max_scroll_top == 0.0 || next == scroll_top {
        return false;
    }
    dom::set_scroll_top(&node, next);
    true
}

fn scroll_dragging(scroller: ScrollerHandle, event: &WebWheelEvent) {
    if scroll_by_wheel(scroller, event) && event.cancelable() {
        event.prevent_default();
    }
}

#[derive(Clone, Copy)]
struct ScrollMemory {
    pending: Ref<Option<f64>>,
    armed: Ref<Option<f64>>,
    timer: Ref<Option<Timer>>,
}

impl ScrollMemory {
    fn persist(self) {
        if let Some(scroll_top) = self.pending.take() {
            self.armed.set(None);
            update_guild_list_scroll(scroll_top);
        }
    }

    /// Once it has stood still for a moment.
    fn arm(self) {
        if self.timer.with(Option::is_some) {
            return;
        }
        self.armed.set(self.pending.get());
        self.timer.set(Some(Timer::after(GUILD_LIST_SCROLL_PERSIST_IDLE_MS, move || {
            later(self.timer.take());
            if self.pending.get() == self.armed.get() {
                self.persist();
            } else {
                self.arm();
            }
        })));
    }
}

/// `onScroll` and `onWheel` of the rail.
pub fn use_guild_list_scroll(
    scroller: ScrollerHandle,
    is_dragging: bool,
) -> (Callback<AnyEvent>, Callback<WheelEvent>) {
    let memory = ScrollMemory { pending: use_ref(|| None), armed: use_ref(|| None), timer: use_ref(|| None) };
    let on_scroll = use_callback((), move |event: AnyEvent| {
        memory.pending.set(Some(dom::scroll_top(&event.current_target())));
        memory.arm();
    });
    let on_wheel = use_callback(is_dragging, move |event: WheelEvent| {
        if is_dragging && !event.default_prevented() {
            scroll_dragging(scroller, event.native());
        }
    });
    use_effect(is_dragging, move || {
        (is_dragging && scroller.viewport().is_some()).then(|| {
            let how = Listen { capture: true, passive: Some(false), once: false };
            Listener::with(&dom::window(), "wheel", how, move |event: WebWheelEvent| {
                if scroller.viewport().is_some_and(|node| is_wheel_event_over_element(&event, &node)) {
                    scroll_dragging(scroller, &event);
                }
            })
        })
    });
    use_effect((), move || {
        move || {
            memory.timer.set(None);
            memory.persist();
        }
    });
    let initial_scroll_top = use_ref(guild_list_scroll_top);
    use_effect((), move || {
        let initial = initial_scroll_top.get();
        if let Some(node) = scroller.viewport().filter(|_| initial > 0.0) {
            dom::set_scroll_top(&node, initial);
            update_guild_list_scroll(initial);
        }
    });
    (on_scroll, on_wheel)
}
