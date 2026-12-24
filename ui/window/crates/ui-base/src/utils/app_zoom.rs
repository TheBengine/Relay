// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/AppZoomUtils.ts

use crate::theme::rem_from_px::{clear_rem_scale, rem_scale};
use view::prelude::*;
use view::web::Document;

pub fn app_rem_scale() -> f64 {
    rem_scale(&dom::document())
}

/// `zoom_percent` is what the user chose; `native` zooms the whole window where the app can.
pub fn apply_app_zoom(zoom_percent: f64, native: Option<&dyn Fn(f64)>) {
    let Some(root) = dom::document().document_element().and_then(|root| root.dyn_into::<HtmlElement>().ok()) else {
        return;
    };
    let percent = if zoom_percent.is_finite() { (zoom_percent + 0.5).floor().clamp(50.0, 200.0) } else { 100.0 };
    let style = root.style();
    for name in ["zoom", "--app-zoom-factor", "font-size"] {
        let _ = style.remove_property(name);
    }
    match native {
        Some(set_zoom_factor) => {
            let _ = style.set_property("--custom-zoom", &percent.to_string());
            set_zoom_factor(1.0);
        }
        None => {
            let _ = style.remove_property("--custom-zoom");
        }
    }
    clear_rem_scale(None);
}

/// Width and height of the window the document stands in.
pub fn app_zoom_viewport_size(document: &Document) -> (f64, f64) {
    let Some(window) = document.default_view() else { return (0.0, 0.0) };
    let root = document.document_element();
    let or_root = |size: Result<JsValue, JsValue>, fallback: fn(&web::Element) -> i32| {
        size.ok()
            .and_then(|size| size.as_f64())
            .filter(|size| *size != 0.0)
            .unwrap_or_else(|| root.as_ref().map_or(0.0, |root| f64::from(fallback(root))))
    };
    (
        or_root(window.inner_width(), web::Element::client_width),
        or_root(window.inner_height(), web::Element::client_height),
    )
}

pub fn app_zoom_css_px(value: f64) -> Str {
    px(if value.is_finite() { value } else { 0.0 })
}
