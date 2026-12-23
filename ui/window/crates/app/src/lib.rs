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
    let root = dom::document().get_element_by_id("root").expect("in index.html");
    let shown = view::Root::new(&root);
    shown.render(jsx! { <App/> });
    // For as long as the page is open.
    std::mem::forget(shown);
}
