// SPDX-License-Identifier: AGPL-3.0-or-later
// After calculatePosition of react-aria, for "bottom start" at a distance of 8

use view::prelude::*;
use view::web::Element;

const PADDING: f64 = 12.0;
const OFFSET: f64 = 8.0;

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Placed {
    is_above: bool,
    left: f64,
    /// From the top, or from the bottom when above.
    edge: f64,
    max_height: f64,
    anchor: (f64, f64),
    trigger_width: f64,
}

impl Placed {
    pub fn side(&self) -> &'static str {
        if self.is_above { "top" } else { "bottom" }
    }
    pub fn style(&self) -> Style {
        style! {
            "position" => "absolute", "z-index" => "100000", "max-height" => px(self.max_height), "left" => px(self.left),
            if self.is_above { "bottom" } else { "top" } => px(self.edge),
            "--trigger-anchor-point" => format!("{}px {}px", self.anchor.0, self.anchor.1),
            "--trigger-width" => px(self.trigger_width),
        }
    }
}

/// Below the trigger, above when it does not fit there and there is more room.
pub(super) fn place(trigger: &Element, popover: &Element) -> Placed {
    let window = dom::window();
    let page = dom::document().document_element();
    let size = |inner: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| inner.ok().and_then(|size| size.as_f64()).unwrap_or(0.0);
    let (width, height) = page.as_ref().map_or((0.0, 0.0), |page| (f64::from(page.client_width()), f64::from(page.client_height())));
    let viewport_height = size(window.inner_height());
    let (scroll_left, scroll_top) = page.map_or((0.0, 0.0), |page| (dom::scroll_left(&page), dom::scroll_top(&page)));

    // Its size without what was found for it before.
    let (mut own_width, mut own_height) = (0.0, 0.0);
    if let Some(popover) = popover.dyn_ref::<HtmlElement>() {
        let style = popover.style();
        let names = ["top", "bottom", "max-height"];
        let before = names.map(|name| style.get_property_value(name).unwrap_or_default());
        let _ = style.set_property("top", "0px");
        let _ = style.remove_property("bottom");
        let _ = style.set_property("max-height", &format!("{viewport_height}px"));
        (own_width, own_height) = (f64::from(popover.offset_width()), f64::from(popover.offset_height()));
        for (name, value) in names.iter().zip(before) {
            let _ = style.set_property(name, &value);
        }
    }
    let rect = trigger.get_bounding_client_rect();
    let (top, left) = (rect.top() + scroll_top, rect.left() + scroll_left);
    let below = (viewport_height - rect.top() - rect.height() - PADDING - OFFSET).max(0.0);
    let above = (rect.top() - PADDING - OFFSET).max(0.0);
    let is_above = own_height > below && above > below;

    let from_window = left - scroll_left;
    let moved = if from_window < PADDING {
        PADDING - from_window
    } else if from_window + own_width > width - PADDING {
        (width - PADDING - from_window - own_width).max(PADDING - from_window)
    } else {
        0.0
    };
    let (edge, max_height) = if is_above {
        let bottom = (height - top + OFFSET).floor();
        (bottom, (height - bottom - scroll_top - PADDING).max(0.0))
    } else {
        let edge = (top + rect.height() + OFFSET).floor();
        (edge, (viewport_height - (edge - scroll_top) - PADDING).max(0.0))
    };
    let anchor = (0.0 - moved, if is_above { own_height.min(max_height) } else { 0.0 });
    Placed { is_above, left: left + moved, edge, max_height, anchor, trigger_width: rect.width() }
}
