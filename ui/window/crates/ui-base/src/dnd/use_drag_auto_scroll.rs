// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useDragAutoScroll.ts

use super::{use_drag_drop_manager, DragDropMonitor};
use crate::utils::scroll_viewport_geometry::{measure_visible_scroll_viewport_rect, VisibleScrollViewportRect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::MutationWatch;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DragAutoScrollAxis {
    Horizontal,
    #[default]
    Vertical,
}

const EDGE_SIZE_PX: f64 = 72.0;
const OUTSIDE_TOLERANCE_PX: f64 = 24.0;
const MIN_SPEED_PX_PER_SECOND: f64 = 120.0;
const MAX_SPEED_PX_PER_SECOND: f64 = 960.0;
const MAX_FRAME_DELTA_MS: f64 = 32.0;

fn get_scroll_velocity(pointer: f64, start: f64, end: f64) -> f64 {
    if pointer < start - OUTSIDE_TOLERANCE_PX || pointer > end + OUTSIDE_TOLERANCE_PX {
        return 0.0;
    }
    let edge_size = EDGE_SIZE_PX.min((end - start) / 3.0);
    if edge_size <= 0.0 {
        return 0.0;
    }
    let speed = |inside: f64| {
        let intensity = (inside / edge_size).min(1.0);
        MIN_SPEED_PX_PER_SECOND.max(MAX_SPEED_PX_PER_SECOND * intensity * intensity)
    };
    if pointer < start + edge_size {
        -speed(start + edge_size - pointer)
    } else if pointer > end - edge_size {
        speed(pointer - (end - edge_size))
    } else {
        0.0
    }
}

struct AutoScroll {
    axis: DragAutoScrollAxis,
    monitor: DragDropMonitor,
    get_scroll_element: Callback<(), Option<HtmlElement>>,
    frame: RefCell<Option<Frame>>,
    last_frame_time: Cell<Option<f64>>,
    resize: RefCell<Option<Listener>>,
    layout: RefCell<Option<MutationWatch>>,
    scroll_element: RefCell<Option<HtmlElement>>,
    bounds: Cell<Option<VisibleScrollViewportRect>>,
    pointer: Cell<(f64, f64)>,
}

impl AutoScroll {
    fn stop(&self) {
        self.frame.take();
        self.last_frame_time.set(None);
    }

    fn update_scroll_element(self: &Rc<Self>, element: &HtmlElement) {
        let changed = self.scroll_element.borrow().as_ref() != Some(element);
        if !changed && self.bounds.get().is_some() {
            return;
        }
        self.scroll_element.replace(Some(element.clone()));
        self.bounds.set(Some(measure_visible_scroll_viewport_rect(element)));
        if !changed {
            return;
        }
        let measure_again = {
            let this = Rc::downgrade(self);
            move || {
                if let Some(this) = this.upgrade() {
                    this.bounds.set(None);
                    this.synchronize_pointer();
                }
            }
        };
        if self.resize.borrow().is_none() {
            let again = measure_again.clone();
            self.resize.replace(Some(Listener::new(&dom::window(), "resize", move |_: web::Event| again())));
        }
        let options = web::MutationObserverInit::new();
        options.set_attributes(true);
        options.set_attribute_filter(&js_sys::Array::of2(&"class".into(), &"style".into()));
        let watch = MutationWatch::new(element, &options, move |_| measure_again());
        let mut ancestor = element.parent_element();
        while let Some(node) = ancestor {
            let _ = watch.observer().observe_with_options(&node, &options);
            ancestor = node.parent_element();
        }
        let old = self.layout.replace(Some(watch));
        crate::utils::later::later(old);
    }

    fn get_velocity(&self) -> f64 {
        let Some(bounds) = self.bounds.get() else { return 0.0 };
        let (x, y) = self.pointer.get();
        match self.axis {
            DragAutoScrollAxis::Vertical if x < bounds.left || x > bounds.right => 0.0,
            DragAutoScrollAxis::Vertical => get_scroll_velocity(y, bounds.top, bounds.bottom),
            DragAutoScrollAxis::Horizontal if y < bounds.top || y > bounds.bottom => 0.0,
            DragAutoScrollAxis::Horizontal => get_scroll_velocity(x, bounds.left, bounds.right),
        }
    }

    fn ask_for_frame(self: &Rc<Self>) {
        let this = Rc::downgrade(self);
        let frame = Frame::next(move |time| {
            if let Some(this) = this.upgrade() {
                this.run_animation_frame(time);
            }
        });
        self.frame.replace(Some(frame));
    }

    fn run_animation_frame(self: &Rc<Self>, timestamp: f64) {
        self.frame.take();
        let element = self.get_scroll_element.call(()).filter(|_| self.monitor.is_dragging());
        let Some(element) = element else { return self.stop() };
        self.update_scroll_element(&element);
        let velocity = self.get_velocity();
        if velocity == 0.0 {
            return self.stop();
        }
        let previous = self.last_frame_time.replace(Some(timestamp)).unwrap_or(timestamp - 16.0);
        let elapsed = (timestamp - previous).max(0.0).min(MAX_FRAME_DELTA_MS);
        // With fractions, which web-sys's `scroll_top` cuts off.
        let read = |name: &str| js_sys::Reflect::get(&element, &name.into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let (place, scroll_size, viewport_size) = match self.axis {
            DragAutoScrollAxis::Vertical => ("scrollTop", element.scroll_height(), element.client_height()),
            DragAutoScrollAxis::Horizontal => ("scrollLeft", element.scroll_width(), element.client_width()),
        };
        let current = read(place);
        let maximum = f64::from(scroll_size - viewport_size).max(0.0);
        let next = (current + velocity * (elapsed / 1000.0)).max(0.0).min(maximum);
        if next == current {
            return self.stop();
        }
        let _ = js_sys::Reflect::set(&element, &place.into(), &next.into());
        self.ask_for_frame();
    }

    fn synchronize_pointer(self: &Rc<Self>) {
        let at = self.monitor.get_client_offset().filter(|_| self.monitor.is_dragging());
        let (Some(at), Some(element)) = (at, self.get_scroll_element.call(())) else { return self.stop() };
        self.pointer.set((at.x, at.y));
        self.update_scroll_element(&element);
        if self.get_velocity() == 0.0 {
            return self.stop();
        }
        if self.frame.borrow().is_none() {
            self.ask_for_frame();
        }
    }
}

/// While `active`, a drag near the edges of the scrolling element scrolls it.
/// `get_scroll_element` should come from `use_callback`.
pub fn use_drag_auto_scroll(
    active: bool,
    axis: DragAutoScrollAxis,
    get_scroll_element: Callback<(), Option<HtmlElement>>,
) {
    let manager = use_drag_drop_manager();
    use_effect((active, axis, manager.clone(), get_scroll_element.clone()), move || {
        active.then(|| {
            let monitor = manager.get_monitor().clone();
            let scroll = Rc::new(AutoScroll {
                axis,
                monitor: monitor.clone(),
                get_scroll_element,
                frame: RefCell::default(),
                last_frame_time: Cell::default(),
                resize: RefCell::default(),
                layout: RefCell::default(),
                scroll_element: RefCell::default(),
                bounds: Cell::default(),
                pointer: Cell::default(),
            });
            let on_offset = monitor.subscribe_to_offset_change(with!((scroll) move || scroll.synchronize_pointer()));
            let on_state =
                monitor.subscribe_to_state_change(with!((scroll) move || scroll.synchronize_pointer()), None);
            scroll.synchronize_pointer();
            move || {
                drop((on_offset, on_state));
                scroll.stop();
            }
        })
    });
}
