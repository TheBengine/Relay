// SPDX-License-Identifier: AGPL-3.0-or-later

//! The window itself.

#[cfg(target_arch = "wasm32")]
mod small_pieces;

use view::dom;
use wasm_bindgen::prelude::wasm_bindgen;

#[cfg(target_arch = "wasm32")]
#[global_allocator]
static MEMORY: small_pieces::SmallPieces = small_pieces::SmallPieces::new();

#[wasm_bindgen]
extern "C" {
    /// crash.js, in the page itself.
    #[wasm_bindgen(js_namespace = window, js_name = __relayCrash)]
    fn show_crash(error: &str, shown: bool);
}

#[wasm_bindgen(start)]
fn start() {
    // First, as every root asks for it once and it would take the place of ours.
    dom::show_panics();
    std::panic::set_hook(Box::new(|info| {
        let root = dom::document().get_element_by_id("root");
        show_crash(&info.to_string(), root.is_some_and(|root| root.child_element_count() > 0));
    }));
    dom::protect_storage();
    // app/I18n.ts; Relay's window is English on every PC.
    if let Some(html) = dom::document().document_element() {
        let _ = html.set_attribute("lang", "en-GB");
        let _ = html.set_attribute("dir", "ltr");
    }
    ui::utils::image_retention::install_image_retention(&dom::document()).forever();
    markdown::start();
    area_media::start();
    area_frame::register();
    area_channels::register();
    area_people::register();
    area_messages::register();
    area_media::register();
    area_actions::register();
    area_composer::register();
    area_pickers::register();
    area_search::register();
    area_profiles::register();
    area_settings::register();
    area_preferences::register();
    area_community::register();
    area_calls::register();
    area_sharing::register();
    area_relay::register();
    let root = dom::document().get_element_by_id("root").expect("in index.html");
    view::spawn(area_frame::boot(root));
}
