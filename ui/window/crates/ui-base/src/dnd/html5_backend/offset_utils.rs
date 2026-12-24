// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-html5-backend 16: OffsetUtils.ts, MonotonicInterpolant.ts, getEmptyImage.ts

use crate::dnd::dnd_core::{DragPreviewOptions, XYCoord};
use view::prelude::*;
use view::web::{Element, HtmlImageElement};

/// A picture of nothing, for drags that draw themselves:
/// `preview.connect_with(&get_empty_image(), DragPreviewOptions { capture_dragging_state: true, ..Default::default() })`.
pub fn get_empty_image() -> Element {
    thread_local! {
        static EMPTY: Element = {
            let image = dom::document().create_element("img").expect("the browser has it");
            let _ = image.set_attribute("src", "data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==");
            image
        };
    }
    EMPTY.with(Element::clone)
}

pub(crate) fn get_node_client_offset(node: &Element) -> XYCoord {
    let rect = node.get_bounding_client_rect();
    XYCoord { x: rect.left(), y: rect.top() }
}

pub(super) fn get_event_client_offset(event: &web::MouseEvent) -> XYCoord {
    XYCoord { x: f64::from(event.client_x()), y: f64::from(event.client_y()) }
}

/// Where in the preview the pointer holds it.
pub(super) fn get_drag_preview_offset(
    source: &Element,
    preview: &Element,
    client_offset: XYCoord,
    options: &DragPreviewOptions,
) -> XYCoord {
    // A picture that is not on the page has only its own size.
    let image = preview
        .dyn_ref::<HtmlImageElement>()
        .filter(|image| !dom::document().document_element().is_some_and(|root| root.contains(Some(image))));
    let from = get_node_client_offset(if image.is_some() { source } else { preview });
    let offset = XYCoord { x: client_offset.x - from.x, y: client_offset.y - from.y };
    let (width, height) = source
        .dyn_ref::<HtmlElement>()
        .map_or((0.0, 0.0), |source| (f64::from(source.offset_width()), f64::from(source.offset_height())));
    let (preview_width, preview_height) =
        image.map_or((width, height), |image| (f64::from(image.width()), f64::from(image.height())));
    let along = |offset: f64, source: f64, preview: f64, anchor: f64| {
        interpolate(
            [0.0, 0.5, 1.0],
            // Docked at the start, aligned at the middle, docked at the end.
            [offset, offset / source * preview, offset + preview - source],
            anchor,
        )
    };
    XYCoord {
        x: options.offset_x.unwrap_or_else(|| along(offset.x, width, preview_width, options.anchor_x)),
        y: options.offset_y.unwrap_or_else(|| along(offset.y, height, preview_height, options.anchor_y)),
    }
}

/// `MonotonicInterpolant`: a smooth curve through three points that never overshoots them.
fn interpolate(xs: [f64; 3], ys: [f64; 3], x: f64) -> f64 {
    if let Some(place) = xs.iter().position(|known| *known == x) {
        return ys[place];
    }
    let dxs = [xs[1] - xs[0], xs[2] - xs[1]];
    let ms = [(ys[1] - ys[0]) / dxs[0], (ys[2] - ys[1]) / dxs[1]];
    let middle = if ms[0] * ms[1] <= 0.0 {
        0.0
    } else {
        let common = dxs[0] + dxs[1];
        3.0 * common / ((common + dxs[1]) / ms[0] + (common + dxs[0]) / ms[1])
    };
    let c1s = [ms[0], middle, ms[1]];
    let i = usize::from(x > xs[1]);
    let common = c1s[i] + c1s[i + 1] - 2.0 * ms[i];
    let c2 = (ms[i] - c1s[i] - common) / dxs[i];
    let c3 = common / dxs[i] / dxs[i];
    let diff = x - xs[i];
    ys[i] + c1s[i] * diff + c2 * diff * diff + c3 * diff * diff * diff
}
