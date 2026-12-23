// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useDragAutoScroll.ts

use super::drag_monitor;
use crate::utils::scroll_viewport_geometry::{measure_visible_scroll_viewport_rect, VisibleScrollViewportRect};
use view::prelude::*;
use view::MutationWatch;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DragAutoScrollAxis {
    Horizontal,
    #[default]
    Vertical,
}

/// Scrolls while something is dragged near an edge.
pub struct DragAutoScroll {
    pub active: bool,
    pub axis: DragAutoScrollAxis,
    pub get_scroll_element: Callback<(), Option<HtmlElement>>,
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
        return -speed(start + edge_size - pointer);
    }
    if pointer > end - edge_size {
        return speed(pointer - (end - edge_size));
    }
    0.0
}

#[derive(Default)]
struct Scrolling {
    frame: Option<Frame>,
    resized: Option<Listener>,
    layout: Option<MutationWatch>,
    last_frame_time: Option<f64>,
    element: Option<HtmlElement>,
    bounds: Option<VisibleScrollViewportRect>,
    pointer: (f64, f64),
}

#[derive(Clone)]
struct AutoScroll {
    axis: DragAutoScrollAxis,
    get_scroll_element: Callback<(), Option<HtmlElement>>,
    now: Ref<Scrolling>,
}

impl AutoScroll {
    fn stop_animation(&self) {
        let frame = self.now.update(|now| {
            now.last_frame_time = None;
            now.frame.take()
        });
        drop(frame);
    }

    fn update_scroll_element(&self, element: &HtmlElement) {
        let same = self.now.with(|now| now.element.as_ref() == Some(element));
        if same && self.now.with(|now| now.bounds.is_some()) {
            return;
        }
        let bounds = measure_visible_scroll_viewport_rect(element);
        self.now.update(|now| {
            now.element = Some(element.clone());
            now.bounds = Some(bounds);
        });
        if same {
            return;
        }
        let this = self.clone();
        let place_changed = Callback::new(move |()| {
            this.now.update(|now| now.bounds = None);
            this.synchronize_pointer();
        });
        let options = web::MutationObserverInit::new();
        options.set_attributes(true);
        options.set_attribute_filter(&js_sys::Array::of2(&"class".into(), &"style".into()));
        let layout = MutationWatch::new(element, &options, with!((place_changed) move |_| place_changed.run()));
        let mut ancestor = element.parent_element();
        while let Some(at) = ancestor {
            let _ = layout.observer().observe_with_options(&at, &options);
            ancestor = at.parent_element();
        }
        let old = self.now.update(|now| {
            let resized = now.resized.is_none().then(|| {
                Listener::new(&dom::window(), "resize", move |_: web::Event| place_changed.run())
            });
            if resized.is_some() {
                now.resized = resized;
            }
            now.layout.replace(layout)
        });
        drop(old);
    }

    fn velocity(&self) -> f64 {
        let (Some(bounds), (x, y)) = self.now.with(|now| (now.bounds, now.pointer)) else { return 0.0 };
        match self.axis {
            DragAutoScrollAxis::Vertical if x < bounds.left || x > bounds.right => 0.0,
            DragAutoScrollAxis::Vertical => get_scroll_velocity(y, bounds.top, bounds.bottom),
            DragAutoScrollAxis::Horizontal if y < bounds.top || y > bounds.bottom => 0.0,
            DragAutoScrollAxis::Horizontal => get_scroll_velocity(x, bounds.left, bounds.right),
        }
    }

    /// Answers whether to go on.
    fn step(&self, timestamp: f64) -> bool {
        let Some(element) = self.get_scroll_element.run().filter(|_| drag_monitor::is_dragging()) else { return false };
        self.update_scroll_element(&element);
        let velocity = self.velocity();
        if velocity == 0.0 {
            return false;
        }
        let previous = self.now.update(|now| now.last_frame_time.replace(timestamp)).unwrap_or(timestamp - 16.0);
        let elapsed_ms = (timestamp - previous).max(0.0).min(MAX_FRAME_DELTA_MS);
        let vertical = self.axis == DragAutoScrollAxis::Vertical;
        let (current, scroll_size, viewport_size) = if vertical {
            (dom::scroll_top(&element), element.scroll_height(), element.client_height())
        } else {
            (dom::scroll_left(&element), element.scroll_width(), element.client_width())
        };
        let maximum = f64::from(scroll_size - viewport_size).max(0.0);
        let next = (current + velocity * (elapsed_ms / 1000.0)).max(0.0).min(maximum);
        if next == current {
            return false;
        }
        if vertical {
            dom::set_scroll_top(&element, next);
        } else {
            dom::set_scroll_left(&element, next);
        }
        true
    }

    fn synchronize_pointer(&self) {
        let element = drag_monitor::is_dragging().then(|| self.get_scroll_element.run()).flatten();
        let (Some(pointer), Some(element)) = (drag_monitor::client_offset(), element) else {
            return self.stop_animation();
        };
        self.now.update(|now| now.pointer = pointer);
        self.update_scroll_element(&element);
        if self.velocity() == 0.0 {
            return self.stop_animation();
        }
        if self.now.with(|now| now.frame.is_none()) {
            let this = self.clone();
            let frame = Frame::each(move |timestamp| {
                let more = this.step(timestamp);
                if !more {
                    this.stop_animation();
                }
                more
            });
            self.now.update(|now| now.frame = Some(frame));
        }
    }
}

pub fn use_drag_auto_scroll(options: DragAutoScroll) {
    let DragAutoScroll { active, axis, get_scroll_element } = options;
    let now = use_ref(Scrolling::default);
    use_effect((active, axis, get_scroll_element.clone()), move || {
        if !active {
            return None;
        }
        let scroll = AutoScroll { axis, get_scroll_element, now };
        let watching = drag_monitor::subscribe(with!((scroll) move || scroll.synchronize_pointer()));
        scroll.synchronize_pointer();
        Some((watching, move || now.set(Scrolling::default())))
    });
}

#[cfg(test)]
mod tests {
    use super::get_scroll_velocity;

    #[test]
    fn velocity() {
        let at = |pointer| get_scroll_velocity(pointer, 100.0, 700.0);
        assert_eq!(at(400.0), 0.0);
        assert_eq!(at(75.0), 0.0);
        assert_eq!(at(80.0), -960.0);
        assert_eq!(at(171.0), -120.0);
        assert_eq!(at(136.0), -240.0);
        assert_eq!(at(664.0), 240.0);
        assert_eq!(at(725.0), 0.0);
        assert_eq!(get_scroll_velocity(0.0, 0.0, 0.0), 0.0);
    }
}
