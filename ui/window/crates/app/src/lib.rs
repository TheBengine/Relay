// SPDX-License-Identifier: AGPL-3.0-or-later

//! The window itself.

use icons::{IconStyle, Weight, ICON_STYLE};
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

#[component]
fn App() -> Node {
    let style = IconStyle { color: "currentColor".into(), weight: Weight::Fill, size: None };
    ICON_STYLE.provide(style, jsx! { <div data-flx="app.app"><icons::ChatCircleIcon size={48} />"Relay"</div> })
}

#[wasm_bindgen(start)]
fn start() {
    dom::show_panics();
    markdown::start();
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
    let shown = view::Root::new(&root);
    shown.render(jsx! { <App/> });
    // For as long as the page is open.
    std::mem::forget(shown);
}
