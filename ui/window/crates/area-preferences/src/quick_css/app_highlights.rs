// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/AppHighlights.ts

//! Frames around parts of the window, over everything but the editor.

use view::prelude::*;
use view::web::Element;

const HIGHLIGHT_BOX_LIMIT: usize = 200;
pub const APP_HIGHLIGHT_ATTRIBUTE: &str = "data-quick-css-highlight";

pub const HOST_STYLE: &str = "position: fixed !important;inset: 0 !important;width: 100vw !important;height: 100vh !important;\
margin: 0 !important;padding: 0 !important;border: none !important;background: transparent !important;overflow: visible !important;\
pointer-events: none !important;display: block !important;visibility: visible !important;opacity: 1 !important";
const BOX_STYLE: &str = "position: absolute;box-sizing: border-box;border: 2px solid var(--brand-primary, #4641d9);\
background: color-mix(in srgb, var(--brand-primary, #4641d9) 14%, transparent);border-radius: 2px";

pub fn window_size() -> (f64, f64) {
    let number = |value: Result<JsValue, JsValue>| value.ok().and_then(|value| value.as_f64()).unwrap_or_default();
    (number(dom::window().inner_width()), number(dom::window().inner_height()))
}
pub fn editor_panel() -> Option<view::web::DomRect> {
    let panel = dom::document().query_selector("[data-quick-css-panel]").ok().flatten()?;
    Some(panel.get_bounding_client_rect())
}

pub fn exclude_editor_panel(host: &HtmlElement) {
    let rect = editor_panel().filter(|rect| rect.width() != 0.0 && rect.height() != 0.0);
    let clip = rect.map_or("none".to_owned(), |rect| {
        let (width, height) = window_size();
        let (left, top, right, bottom) = (rect.left(), rect.top(), rect.right(), rect.bottom());
        format!(
            "polygon(evenodd, 0 0, {width}px 0, {width}px {height}px, 0 {height}px, 0 0, {left}px {top}px, {right}px {top}px, \
             {right}px {bottom}px, {left}px {bottom}px, {left}px {top}px)"
        )
    });
    let _ = host.style().set_property_with_priority("clip-path", &clip, "important");
}

/// A `div` of the window itself.
pub fn div(style: &str) -> HtmlElement {
    let element: HtmlElement = dom::document().create_element("div").expect("a div").unchecked_into();
    let _ = element.set_attribute("style", style);
    element
}
/// The box over the whole window that the frames stand in.
pub fn highlight_host() -> HtmlElement {
    let host = div(HOST_STYLE);
    let _ = host.set_attribute(APP_HIGHLIGHT_ATTRIBUTE, "");
    let _ = host.set_attribute("popover", "manual");
    host
}
pub fn show_host(host: &HtmlElement) {
    if let Some(root) = dom::document().document_element() {
        let _ = root.append_child(host);
    }
    let _ = host.show_popover();
}
pub fn frame(style: &str, element: &Element) -> Option<HtmlElement> {
    let rect = element.get_bounding_client_rect();
    if rect.width() == 0.0 && rect.height() == 0.0 {
        return None;
    }
    let (left, top, width, height) = (rect.left(), rect.top(), rect.width(), rect.height());
    Some(div(&format!("{style};left:{left}px;top:{top}px;width:{width}px;height:{height}px")))
}

/// Until what it answers is dropped.
#[must_use = "the frames go when this is dropped"]
pub fn show_app_highlights(elements: &[Element]) -> Cleanup {
    let host = highlight_host();
    let _ = host.set_attribute("aria-hidden", "true");
    exclude_editor_panel(&host);
    for frame in elements.iter().take(HIGHLIGHT_BOX_LIMIT).filter_map(|element| frame(BOX_STYLE, element)) {
        let _ = host.append_child(&frame);
    }
    show_host(&host);
    Cleanup::new(move || host.remove())
}
