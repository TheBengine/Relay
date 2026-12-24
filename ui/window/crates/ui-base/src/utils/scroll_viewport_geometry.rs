// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/ScrollViewportGeometry.ts
//
// The part of a scrolling box that nothing covers: the composer lies over the
// foot of the message column.

use view::prelude::*;

const SCROLLER_TRACK_BLOCK_END_INSET_VARIABLE: &str = "--scroller-track-block-end-inset";
const RESOLVED_LENGTH_VARIABLE: &str = "--resolved-scroll-viewport-length";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VisibleScrollViewportRect {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
    pub bottom_inset: f64,
}

/// `12.5px` as a number, for exactly `-?digits[.digits]px`.
fn css_pixels(source: &str) -> Option<f64> {
    let number = source.strip_suffix("px")?;
    let digits = number.strip_prefix('-').unwrap_or(number);
    let plain = !digits.is_empty() && !digits.ends_with('.') && digits.chars().all(|c| c.is_ascii_digit() || c == '.');
    plain.then(|| number.parse().ok()).flatten()
}

fn resolve_css_pixel_length(element: &HtmlElement, property: &str) -> f64 {
    let document = element.owner_document().unwrap_or_else(dom::document);
    let window = document.default_view().unwrap_or_else(dom::window);
    let Some(computed) = window.get_computed_style(element).ok().flatten() else { return 0.0 };
    let source = computed.get_property_value(property).unwrap_or_default();
    let source = source.trim();
    if let Some(value) = css_pixels(source) {
        return value;
    }
    if source.is_empty() || source == "0" {
        return 0.0;
    }
    let Some(probe) = document.create_element("div").ok().and_then(|probe| probe.dyn_into::<HtmlElement>().ok()) else {
        return 0.0;
    };
    let style = probe.style();
    for (name, value) in [
        ("position", "fixed"),
        ("visibility", "hidden"),
        ("pointer-events", "none"),
        ("box-sizing", "border-box"),
        ("width", "0"),
        ("height", &format!("var({RESOLVED_LENGTH_VARIABLE})")),
        ("font-size", &computed.get_property_value("font-size").unwrap_or_default()),
        (RESOLVED_LENGTH_VARIABLE, source),
    ] {
        let _ = style.set_property(name, value);
    }
    if let Some(root) = document.document_element() {
        let _ = root.append_child(&probe);
    }
    let value = probe.get_bounding_client_rect().height();
    probe.remove();
    if value.is_finite() { value } else { 0.0 }
}

fn resolve_scroll_viewport_bottom_inset(element: &HtmlElement) -> f64 {
    resolve_css_pixel_length(element, SCROLLER_TRACK_BLOCK_END_INSET_VARIABLE)
        .max(0.0)
        .min(f64::from(element.client_height()))
}

pub fn resolve_visible_scroll_viewport_height(element: &HtmlElement) -> f64 {
    (f64::from(element.client_height()) - resolve_scroll_viewport_bottom_inset(element)).max(0.0)
}

pub fn measure_visible_scroll_viewport_rect(element: &HtmlElement) -> VisibleScrollViewportRect {
    let rect = element.get_bounding_client_rect();
    let bottom_inset = resolve_scroll_viewport_bottom_inset(element);
    VisibleScrollViewportRect {
        top: rect.top(),
        right: rect.right(),
        bottom: rect.top().max(rect.bottom() - bottom_inset),
        left: rect.left(),
        bottom_inset,
    }
}
