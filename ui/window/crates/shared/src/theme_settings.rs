// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/state/{ThemeSettingsState,CustomCssOff}.ts: what the whole window needs

//! The user's own CSS: whether it counts in this tab, and what was wrong when it was applied.

use view::prelude::*;
use view::web::{Storage, Url};

const CUSTOM_CSS_OFF_STORAGE_KEY: &str = "QuickCss:customCssOff";
const CUSTOM_CSS_URL_PARAMETER: &str = "custom_css";
const BLOCKED_URL_LIMIT: usize = 50;

rx::store! {
    pub fn applied_css() -> AppliedCss = {
        capture_custom_css_off_from_location();
        AppliedCss {
            custom_css_off: Obs::new(read_custom_css_off()),
            missing_references: Obs::default(),
            blocked_urls: Obs::default(),
            css_rejected: Obs::new(false),
        }
    };
}

pub struct AppliedCss {
    custom_css_off: Obs<bool>,
    missing_references: Obs<Vec<Str>>,
    blocked_urls: Obs<Vec<Str>>,
    css_rejected: Obs<bool>,
}

fn storage() -> Option<Storage> {
    dom::window().session_storage().ok().flatten()
}
fn read_custom_css_off() -> bool {
    storage().and_then(|storage| storage.get_item(CUSTOM_CSS_OFF_STORAGE_KEY).ok().flatten()).as_deref() == Some("1")
}
fn write_custom_css_off(off: bool) {
    let Some(storage) = storage() else { return };
    let _ = if off { storage.set_item(CUSTOM_CSS_OFF_STORAGE_KEY, "1") } else { storage.remove_item(CUSTOM_CSS_OFF_STORAGE_KEY) };
}

/// `?custom_css=off` in the address starts the window without the user's CSS, `on` brings it back.
fn capture_custom_css_off_from_location() {
    let Some(url) = dom::window().location().href().ok().and_then(|href| Url::new(&href).ok()) else { return };
    let Some(value) = url.search_params().get(CUSTOM_CSS_URL_PARAMETER) else { return };
    if value == "off" || value == "on" {
        write_custom_css_off(value == "off");
    }
    url.search_params().delete(CUSTOM_CSS_URL_PARAMETER);
    if let Ok(history) = dom::window().history() {
        let state = history.state().unwrap_or(JsValue::NULL);
        let _ = history.replace_state_with_url(&state, "", Some(&url.href()));
    }
}

impl AppliedCss {
    /// Neither quick CSS nor saved themes count in this tab, for example because they broke the window.
    pub fn custom_css_off(&self) -> bool {
        self.custom_css_off.get()
    }
    pub fn set_custom_css_off(&self, off: bool) {
        self.custom_css_off.set(off);
        write_custom_css_off(off);
    }
    pub fn toggle_custom_css(&self) {
        self.set_custom_css_off(!self.custom_css_off.get_untracked());
    }

    /// Assets the CSS names that are not in the library.
    pub fn missing_references(&self) -> Vec<Str> {
        self.missing_references.get()
    }
    pub fn set_missing_references(&self, references: Vec<Str>) {
        self.missing_references.set(references);
    }

    /// Addresses the CSS may not load from, the newest last.
    pub fn blocked_urls(&self) -> Vec<Str> {
        self.blocked_urls.get()
    }
    pub fn record_blocked_url(&self, url: Str) {
        let mut urls = self.blocked_urls.get_untracked();
        if !urls.contains(&url) {
            urls.push(url);
            urls.drain(..urls.len().saturating_sub(BLOCKED_URL_LIMIT));
            self.blocked_urls.set(urls);
        }
    }

    /// The browser could not read the CSS at all.
    pub fn css_rejected(&self) -> bool {
        self.css_rejected.get()
    }
    pub fn set_css_rejected(&self, rejected: bool) {
        self.css_rejected.set(rejected);
    }
}
