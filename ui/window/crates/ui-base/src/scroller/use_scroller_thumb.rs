// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/scroller/useScrollerThumb.ts

use super::scroller_math::{calculate_thumb_state, ScrollAxis, ScrollbarThumbState};
use super::ScrollOverflow;
use crate::utils::slider_math::clamp;
use view::prelude::*;
use view::web::Element;

#[derive(Clone)]
struct DragState {
    pointer_id: i32,
    thumb: Element,
    track: Element,
    grip_offset: f64,
}

#[derive(Clone, Copy, PartialEq)]
struct AppliedThumbStyle {
    orientation: ScrollAxis,
    has_track: bool,
    thumb_size: f64,
    thumb_offset: f64,
}

#[derive(Clone, Copy, PartialEq)]
pub struct ScrollerThumbOptions {
    pub orientation: ScrollAxis,
    pub overflow: ScrollOverflow,
    pub min_thumb_size: f64,
    pub scroll_ref: Ref<Option<HtmlElement>>,
    pub show_track: bool,
}

/// The scrollbar's thumb: where it stands is written to the element at once,
/// a render follows only when its size changes.
#[derive(Clone, Copy)]
pub struct ScrollerThumb {
    options: ScrollerThumbOptions,
    is_dragging: State<bool>,
    shown: State<ScrollbarThumbState>,
    /// The newest state, also between renders.
    live: Ref<ScrollbarThumbState>,
    track_element: Ref<Option<Element>>,
    track_watch: Ref<Option<ResizeWatch>>,
    thumb_element: Ref<Option<HtmlElement>>,
    applied: Ref<Option<AppliedThumbStyle>>,
    drag: Ref<Option<DragState>>,
    previous_user_select: Ref<String>,
    previous_cursor: Ref<String>,
}

pub fn use_scroller_thumb(options: ScrollerThumbOptions) -> ScrollerThumb {
    let is_dragging = use_state(|| false);
    let thumb = ScrollerThumb {
        options,
        is_dragging,
        shown: use_state(ScrollbarThumbState::default),
        live: use_ref(ScrollbarThumbState::default),
        track_element: use_ref(|| None),
        track_watch: use_ref(|| None),
        thumb_element: use_ref(|| None),
        applied: use_ref(|| None),
        drag: use_ref(|| None),
        previous_user_select: use_ref(String::new),
        previous_cursor: use_ref(String::new),
    };
    use_effect((), move || move || thumb.track_watch.set(None));
    use_effect((is_dragging.get(), options.orientation), move || {
        is_dragging.get().then(|| {
            let window = dom::window();
            vec![
                Listener::new(&window, "pointermove", move |e: web::PointerEvent| thumb.window_pointer_move(&e)),
                Listener::new(&window, "pointerup", move |_: web::Event| thumb.stop_dragging()),
                Listener::new(&window, "pointercancel", move |_: web::Event| thumb.stop_dragging()),
            ]
        })
    });
    use_effect((), move || move || thumb.stop_dragging());
    use_effect(options, move || thumb.refresh());
    thumb
}

impl ScrollerThumb {
    pub fn is_dragging(self) -> bool {
        self.is_dragging.get()
    }

    /// As of the last change that is worth a render.
    pub fn state(self) -> ScrollbarThumbState {
        self.shown.get()
    }

    fn apply(self, next: ScrollbarThumbState) {
        let Some(thumb) = self.thumb_element.get() else { return };
        let orientation = self.options.orientation;
        let ScrollbarThumbState { has_track, thumb_size, thumb_offset, .. } = next;
        let style = Some(AppliedThumbStyle { orientation, has_track, thumb_size, thumb_offset });
        if self.applied.replace(style) == style {
            return;
        }
        let css = thumb.style();
        let (along, across) = orientation.pick(("width", "height"), ("height", "width"));
        if !has_track {
            for name in ["height", "width", "transform"] {
                let _ = css.remove_property(name);
            }
            return;
        }
        let _ = css.set_property(along, &px(thumb_size));
        let _ = css.remove_property(across);
        let moved = orientation
            .pick(format!("translate3d({thumb_offset}px, 0, 0)"), format!("translate3d(0, {thumb_offset}px, 0)"));
        let _ = css.set_property("transform", &moved);
    }

    fn set_if_changed(self, next: ScrollbarThumbState) {
        let previous = self.live.get();
        if previous == next {
            return;
        }
        self.live.set(next);
        self.apply(next);
        if (ScrollbarThumbState { thumb_offset: next.thumb_offset, ..previous }) != next {
            self.shown.set(next);
        }
    }

    pub fn refresh(self) {
        let ScrollerThumbOptions { orientation, overflow, min_thumb_size, scroll_ref, show_track } = self.options;
        let Some(scroll) = scroll_ref.get().filter(|_| overflow != ScrollOverflow::Hidden && show_track) else {
            self.set_if_changed(ScrollbarThumbState::default());
            return;
        };
        let track_size = self.track_element.get().map(|track| {
            let rect = track.get_bounding_client_rect();
            orientation.pick(rect.width(), rect.height())
        });
        let force_track = overflow == ScrollOverflow::Scroll;
        self.set_if_changed(calculate_thumb_state(orientation.metrics(&scroll), min_thumb_size, force_track, track_size));
    }

    pub fn set_thumb_element(self, element: Option<Element>) {
        let there = element.is_some();
        self.thumb_element.set(element.map(JsCast::unchecked_into));
        self.applied.set(None);
        if there {
            self.apply(self.live.get());
        }
    }

    pub fn set_track_element(self, element: Option<Element>) {
        self.track_watch.set(None);
        self.track_element.set(element.clone());
        if let Some(element) = element {
            self.track_watch.set(Some(ResizeWatch::new(&[&element], move |_| self.refresh())));
            self.refresh();
        }
    }

    fn stop_dragging(self) {
        if let Some(drag) = self.drag.take() {
            let _ = drag.thumb.release_pointer_capture(drag.pointer_id);
        }
        self.is_dragging.set(false);
        let style = dom::body().style();
        for (name, previous) in [("user-select", self.previous_user_select), ("cursor", self.previous_cursor)] {
            let previous = previous.replace(String::new());
            let _ = if previous.is_empty() {
                style.remove_property(name).map(drop)
            } else {
                style.set_property(name, &previous)
            };
        }
    }

    fn window_pointer_move(self, event: &web::PointerEvent) {
        let orientation = self.options.orientation;
        let (Some(drag), Some(scroll)) = (self.drag.get(), self.options.scroll_ref.get()) else { return };
        let live = self.live.get();
        let track_travel = (live.track_size - live.thumb_size).max(1.0);
        let max_scroll = live.max_scroll_position;
        if max_scroll <= 0.0 {
            return;
        }
        let desired_offset = orientation.pointer_in(&drag.track, event) - drag.grip_offset;
        let ratio = clamp(desired_offset / track_travel, 0.0, 1.0);
        orientation.set_scroll_position(&scroll, ratio * max_scroll);
        self.set_if_changed(ScrollbarThumbState { thumb_offset: ratio * track_travel, ..live });
    }

    pub fn thumb_pointer_down(self, event: &PointerEvent) {
        let live = self.live.get();
        if event.button() != 0 || live.max_scroll_position <= 0.0 || self.options.scroll_ref.get().is_none() {
            return;
        }
        let thumb = event.current_target();
        let Some(track) = thumb.parent_element() else { return };
        let grip_offset = self.options.orientation.pointer_in(&track, event) - live.thumb_offset;
        let _ = thumb.set_pointer_capture(event.pointer_id());
        self.drag.set(Some(DragState { pointer_id: event.pointer_id(), thumb, track, grip_offset }));
        let style = dom::body().style();
        self.previous_user_select.set(style.get_property_value("user-select").unwrap_or_default());
        let _ = style.set_property("user-select", "none");
        self.previous_cursor.set(style.get_property_value("cursor").unwrap_or_default());
        let _ = style.set_property("cursor", "grabbing");
        self.is_dragging.set(true);
        event.prevent_default();
        event.stop_propagation();
    }

    pub fn track_pointer_down(self, event: &PointerEvent) {
        let orientation = self.options.orientation;
        let live = self.live.get();
        if event.button() != 0 || live.max_scroll_position <= 0.0 {
            return;
        }
        if event.target_element().and_then(|target| target.get_attribute("data-scroller-thumb")).as_deref() == Some("true") {
            return;
        }
        let Some(scroll) = self.options.scroll_ref.get() else { return };
        let pointer = orientation.pointer_in(&event.current_target(), event);
        let track_travel = (live.track_size - live.thumb_size).max(1.0);
        let ratio = clamp((pointer - live.thumb_size / 2.0) / track_travel, 0.0, 1.0);
        orientation.set_scroll_position(&scroll, ratio * live.max_scroll_position);
        self.set_if_changed(ScrollbarThumbState { thumb_offset: ratio * track_travel, ..live });
        event.prevent_default();
    }
}
