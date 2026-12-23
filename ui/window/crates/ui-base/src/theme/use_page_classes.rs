// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/{useDocumentClassToggle,usePlatformClasses}.ts, guessPlatform of
// features/ui/utils/NativeUtils.ts and their use in app/App.tsx

use super::rem_from_px::clear_rem_scale;
use super::windows_font::windows_font;
use crate::accessibility::accessibility;
use crate::utils::json;
use crate::utils::window_focus_interaction_guard::UNFOCUSED_FULLY_INTERACTIVE_CLASS;
use view::prelude::*;

fn set_class(name: &str, on: bool) {
    if let Some(root) = dom::document().document_element() {
        let _ = root.class_list().toggle_with_force(name, on);
    }
}

/// A class on `<html>` for as long as `enabled` holds and the component is there.
pub fn use_document_class(name: &'static str, enabled: bool) {
    use_effect((name, enabled), move || {
        set_class(name, enabled);
        move || set_class(name, false)
    });
}

/// The user's system: `macos`, `windows`, `linux` or `unknown`.
pub fn guess_platform() -> &'static str {
    let navigator = dom::window().navigator();
    let hint = json::field(&navigator, "userAgentData").and_then(|data| json::text_field(&data, "platform"));
    let name = hint.filter(|name| !name.is_empty()).or_else(|| navigator.platform().ok()).unwrap_or_default();
    let name = name.to_lowercase();
    match () {
        _ if name.starts_with("mac") || name.starts_with("darwin") => "macos",
        _ if name.starts_with("win") => "windows",
        _ if name.contains("linux") => "linux",
        _ => "unknown",
    }
}

/// The classes on `<html>` that say what the user set and which system this is: `reduced-motion`,
/// `unfocused-fully-interactive`, `windows-fluxer-sans`, `platform-web`, `platform-linux`...
pub fn use_page_classes() {
    use_document_class("reduced-motion", accessibility().use_reduced_motion());
    use_document_class(UNFOCUSED_FULLY_INTERACTIVE_CLASS, accessibility().stay_interactive_when_unfocused());
    use_document_class("windows-fluxer-sans", windows_font().use_fluxer_sans());
    use_insertion_effect((), || {
        let system = format!("platform-{}", guess_platform());
        let toggle = move |on| {
            set_class("platform-web", on);
            set_class(&system, on);
            clear_rem_scale(None);
        };
        toggle(true);
        move || toggle(false)
    });
}
