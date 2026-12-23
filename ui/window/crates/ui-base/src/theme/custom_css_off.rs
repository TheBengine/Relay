// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/state/CustomCssOff.ts and `customCssOff` of ThemeSettingsState.ts

//! Styles of one's own can be turned off until the window closes, for when they hide what is needed to change them.

use view::prelude::*;

const STORAGE_KEY: &str = "QuickCss:customCssOff";
const URL_PARAMETER: &str = "custom_css";

fn write(off: bool) {
    if let Some(storage) = dom::session_storage() {
        let _ = if off { storage.set_item(STORAGE_KEY, "1") } else { storage.remove_item(STORAGE_KEY) };
    }
}

pub struct CustomCssOff(Obs<bool>);
rx::store! {
    pub fn custom_css_off() -> CustomCssOff =
        CustomCssOff(Obs::new(dom::session_storage().and_then(|storage| storage.get_item(STORAGE_KEY).ok()?).as_deref() == Some("1")));
}

impl CustomCssOff {
    pub fn get(&self) -> bool {
        self.0.get()
    }
    pub fn set(&self, off: bool) {
        self.0.set(off);
        write(off);
    }
    pub fn toggle(&self) {
        self.set(!self.0.get_untracked());
    }
}

/// `?custom_css=off` in the address turns them off, `on` turns them on. Before the first drawing.
pub fn capture_custom_css_off_from_location() {
    let page = dom::window();
    let Some(url) = page.location().href().ok().and_then(|href| web::Url::new(&href).ok()) else { return };
    let Some(value) = url.search_params().get(URL_PARAMETER) else { return };
    if value == "off" || value == "on" {
        write(value == "off");
    }
    url.search_params().delete(URL_PARAMETER);
    if let Ok(history) = page.history() {
        let _ = history.replace_state_with_url(&history.state().unwrap_or(JsValue::NULL), "", Some(&url.href()));
    }
}
