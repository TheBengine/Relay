// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/Positioning.ts

use view::web::Window;

/// The space kept free at the edges of the window, less in a small one.
pub fn adaptive_padding(window: &Window) -> f64 {
    let side = |size: Result<view::wasm_bindgen::JsValue, _>| size.ok().and_then(|size| size.as_f64()).unwrap_or(0.0);
    match side(window.inner_width()).min(side(window.inner_height())) {
        smaller if smaller < 400.0 => 4.0,
        smaller if smaller < 768.0 => 8.0,
        smaller if smaller < 1024.0 => 12.0,
        _ => 16.0,
    }
}
