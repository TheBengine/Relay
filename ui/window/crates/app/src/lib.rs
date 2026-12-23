// SPDX-License-Identifier: AGPL-3.0-or-later

//! The window itself.

mod window_picture;

use view::dom;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
fn start() {
    dom::show_panics();
    // app/I18n.ts; Relay's window is English on every PC.
    if let Some(html) = dom::document().document_element() {
        let _ = html.set_attribute("lang", "en-GB");
        let _ = html.set_attribute("dir", "ltr");
    }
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
    window_picture::start();
    let root = dom::document().get_element_by_id("root").expect("in index.html");
    view::spawn(area_frame::window::boot(root));
}
