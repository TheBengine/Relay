// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/useScrollerViewport.ts

use ui_base::scroller::{Glide, Resized, ScrollerHandle};
use view::prelude::*;
use view::web::ResizeObserverEntry;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewportSize {
    pub width: f64,
    pub height: f64,
}

fn read_content_box_size(element: &HtmlElement) -> Option<ViewportSize> {
    let style = dom::window().get_computed_style(element).ok()??;
    let padding = |side: &str| {
        let text = style.get_property_value(&format!("padding-{side}")).unwrap_or_default();
        text.trim_end_matches("px").parse::<f64>().unwrap_or(0.0)
    };
    let width = f64::from(element.client_width()) - padding("left") - padding("right");
    let height = f64::from(element.client_height()) - padding("top") - padding("bottom");
    (width > 0.0 && height > 0.0).then_some(ViewportSize { width, height })
}

/// What [`use_scroller_viewport`] answers. `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub struct ScrollerViewport {
    scroller: ScrollerHandle,
    size: State<ViewportSize>,
    scroll_top: State<f64>,
    pending_scroll_top: Ref<Option<f64>>,
    scroll_frame: Ref<Option<Frame>>,
    pending_size: Ref<Option<ViewportSize>>,
    size_frame: Ref<Option<Frame>>,
    has_measured: Ref<bool>,
}

/// How large the visible part of a scroller is and how far it is scrolled, at most once a frame.
pub fn use_scroller_viewport(scroller: ScrollerHandle) -> ScrollerViewport {
    let viewport = ScrollerViewport {
        scroller,
        size: use_state(ViewportSize::default),
        scroll_top: use_state(|| 0.0),
        pending_scroll_top: use_ref(|| None),
        scroll_frame: use_ref(|| None),
        pending_size: use_ref(|| None),
        size_frame: use_ref(|| None),
        has_measured: use_ref(|| false),
    };
    use_layout_effect((), move || {
        if viewport.has_measured.get() {
            return;
        }
        if let Some(size) = scroller.viewport().as_ref().and_then(read_content_box_size) {
            viewport.commit_size(size);
        }
    });
    viewport
}

impl ScrollerViewport {
    pub fn size(self) -> ViewportSize {
        self.size.get()
    }
    pub fn scroll_top(self) -> f64 {
        self.scroll_top.get()
    }

    fn commit_size(self, size: ViewportSize) {
        self.pending_size.set(None);
        self.size_frame.set(None);
        self.has_measured.set(true);
        self.size.set(size);
    }

    pub fn use_scroll_handler(self) -> Callback<AnyEvent> {
        use_callback((), move |event: AnyEvent| {
            let element: web::Element = event.current_target();
            self.pending_scroll_top.set(Some(f64::from(element.scroll_top())));
            if self.scroll_frame.with(Option::is_some) {
                return;
            }
            self.scroll_frame.set(Some(Frame::next(move |_| {
                self.scroll_frame.set(None);
                if let Some(scroll_top) = self.pending_scroll_top.take() {
                    self.scroll_top.set(scroll_top);
                }
            })));
        })
    }

    pub fn use_resize_handler(self) -> Callback<(ResizeObserverEntry, Resized)> {
        use_callback((), move |(entry, which): (ResizeObserverEntry, Resized)| {
            if which != Resized::Container {
                return;
            }
            let rect = entry.content_rect();
            let size = ViewportSize { width: rect.width(), height: rect.height() };
            if !self.has_measured.get() && size.width > 0.0 && size.height > 0.0 {
                self.commit_size(size);
                return;
            }
            self.pending_size.set(Some(size));
            if self.size_frame.with(Option::is_some) {
                return;
            }
            self.size_frame.set(Some(Frame::next(move |_| {
                self.size_frame.set(None);
                if let Some(size) = self.pending_size.take() {
                    self.commit_size(size);
                }
            })));
        })
    }

    pub fn jump_to_start_edge(self) {
        self.scroller.scroll_to(0.0, Glide::JUMP);
        self.pending_scroll_top.set(None);
        self.scroll_frame.set(None);
        self.scroll_top.set(0.0);
    }
}
