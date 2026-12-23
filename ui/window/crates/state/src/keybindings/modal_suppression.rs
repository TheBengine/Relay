// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/ModalSuppression.ts

use crate::input::input_keybind::{KeybindConfig, KeybindSection};
use crate::input::keybind_commands::KeybindCommand;
use view::web::{Element, EventTarget, HtmlVideoElement};
use wasm_bindgen::JsCast;

const MODAL_DIALOG_SELECTOR: &str = r#"[role="dialog"][aria-modal="true"], [role="menu"]"#;
const ESCAPE_OWNING_OVERLAY_SELECTOR: &str = r#"[data-popout-key], [role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"], [data-floating-ui-portal]"#;

fn is_inside(target: Option<&EventTarget>, selector: &str) -> bool {
    let element = target.and_then(|target| target.dyn_ref::<Element>());
    element.is_some_and(|element| matches!(element.closest(selector), Ok(Some(_))))
}

pub fn should_suppress_local_shortcut_for_modal_focus(entry: &KeybindConfig, target: Option<&EventTarget>) -> bool {
    use KeybindCommand::*;
    let own_window = match entry.action {
        SystemOpenThemeStudioPopout | SystemToggleCustomCss => return false,
        NavQuickSwitcher | NavQuickSwitcherAccounts => r#"[data-quick-switcher-modal="true"]"#,
        SystemOpenAccountSwitcher => r#"[data-account-switcher-overlay="true"]"#,
        _ => "",
    };
    if entry.section == KeybindSection::VoiceAndVideo || (!own_window.is_empty() && is_inside(target, own_window)) {
        return false;
    }
    is_inside(target, MODAL_DIALOG_SELECTOR)
}

pub fn should_leave_escape_to_overlay(entry: &KeybindConfig, target: Option<&EventTarget>) -> bool {
    entry.combo.key == "Escape"
        && entry.section != KeybindSection::VoiceAndVideo
        && is_inside(target, ESCAPE_OWNING_OVERLAY_SELECTOR)
}

/// `isDocumentFullscreenMedia` of FullscreenMediaUtils.ts
fn is_document_fullscreen_media() -> bool {
    view::dom::document().fullscreen_element().is_some_and(|element| {
        element.has_type::<HtmlVideoElement>()
            || element.matches(r#"[data-embed-media="true"], [data-media-fullscreen-root="true"]"#).unwrap_or(false)
    })
}

/// While a picture or video fills the screen only Escape works.
pub fn should_suppress_shortcut_for_fullscreen_media(key: Option<&str>) -> bool {
    key != Some("Escape") && is_document_fullscreen_media()
}
