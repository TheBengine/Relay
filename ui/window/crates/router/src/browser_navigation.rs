// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/components/router/BrowserNavigation.ts

use js_sys::Reflect;
use view::dom;
use wasm_bindgen::{JsCast, JsValue};

/// `window.navigation`; every WebView2 has it.
pub struct BrowserNavigation(JsValue);

fn read(from: &JsValue, name: &str) -> JsValue {
    Reflect::get(from, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

pub fn browser_navigation() -> Option<BrowserNavigation> {
    let navigation = read(&dom::window(), "navigation");
    read(&navigation, "addEventListener").is_function().then_some(BrowserNavigation(navigation))
}

impl BrowserNavigation {
    pub fn can_go_back(&self) -> Option<bool> {
        read(&self.0, "canGoBack").as_bool()
    }
    pub fn entry_id(&self) -> Option<String> {
        read(&read(&self.0, "currentEntry"), "id").as_string()
    }
    pub fn entry_index(&self) -> Option<i32> {
        let index = read(&read(&self.0, "currentEntry"), "index").as_f64()?;
        (index >= 0.0).then_some(index as i32)
    }
    pub fn target(&self) -> &web_sys::EventTarget {
        self.0.unchecked_ref()
    }
}
