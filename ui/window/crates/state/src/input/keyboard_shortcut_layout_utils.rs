// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/utils/KeyboardShortcutLayoutUtils.ts and packages/desktop_ipc/src/GlobalShortcutKeyNames.ts

use js_sys::{Function, Promise, Reflect};
use ui::keybind_hint::KeyCombo;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub fn is_printable_shortcut_key(key: &str) -> bool {
    base::text::utf16_len(key) == 1
}

/// Whether the letter counts, wherever it is on the keyboard, or else the place of the key.
pub fn should_prefer_layout_key(combo: &KeyCombo) -> bool {
    is_printable_shortcut_key(&combo.key) && !combo.code.as_deref().is_some_and(|code| code.starts_with("Numpad"))
}

/// For the list of shortcuts.
pub fn default_overlay_combo() -> KeyCombo {
    KeyCombo { key: "/".into(), ctrl_or_meta: true, ..KeyCombo::default() }
}
/// Where "/" needs Shift.
pub fn shifted_slash_overlay_combo() -> KeyCombo {
    KeyCombo { key: ".".into(), ctrl_or_meta: true, ..KeyCombo::default() }
}
pub fn default_start_dm_call_combo() -> KeyCombo {
    KeyCombo { code: Some("Quote".into()), ctrl: true, ..KeyCombo::default() }
}

const NON_NUMPAD_PRINTABLE_LAYOUT_CODES: [&str; 50] = [
    "Backquote", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Minus",
    "Equal", "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", "BracketLeft", "BracketRight",
    "Backslash", "KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote", "KeyZ", "KeyX",
    "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash", "IntlBackslash", "IntlRo", "IntlYen",
];

/// `keyCombosEqual`
pub fn key_combos_equal(a: &KeyCombo, b: &KeyCombo) -> bool {
    let plain = |combo: &KeyCombo| KeyCombo {
        global: combo.global.filter(|on| *on),
        enabled: combo.enabled.filter(|on| *on),
        ..combo.clone()
    };
    plain(a) == plain(b)
}

pub struct KeyboardLayoutDefaultCombos {
    pub keyboard_shortcuts_overlay: KeyCombo,
    pub start_dm_call: KeyCombo,
}

/// `layout` answers what a key writes without Shift.
fn combos_for_layout(layout: impl Fn(&str) -> Option<String>) -> KeyboardLayoutDefaultCombos {
    let slash = NON_NUMPAD_PRINTABLE_LAYOUT_CODES.iter().any(|code| layout(code).as_deref() == Some("/"));
    let quote = layout("Quote").filter(|key| is_printable_shortcut_key(key));
    let start_dm_call = default_start_dm_call_combo();
    KeyboardLayoutDefaultCombos {
        keyboard_shortcuts_overlay: if slash { default_overlay_combo() } else { shifted_slash_overlay_combo() },
        start_dm_call: KeyCombo { key: quote.unwrap_or_default().into(), ..start_dm_call },
    }
}

/// `None` where the browser does not tell the layout.
pub async fn get_keyboard_layout_default_combos_for_current_layout() -> Result<Option<KeyboardLayoutDefaultCombos>, JsValue> {
    let keyboard = Reflect::get(&view::dom::window().navigator(), &"keyboard".into())?;
    if !keyboard.is_object() {
        return Ok(None);
    }
    let Ok(get_layout_map) = Reflect::get(&keyboard, &"getLayoutMap".into())?.dyn_into::<Function>() else { return Ok(None) };
    let layout = JsFuture::from(get_layout_map.call0(&keyboard)?.dyn_into::<Promise>()?).await?;
    let get: Function = Reflect::get(&layout, &"get".into())?.dyn_into()?;
    Ok(Some(combos_for_layout(|code| get.call1(&layout, &code.into()).ok()?.as_string())))
}

pub fn should_use_keyboard_shortcuts_overlay_fallback(key: &str, code: &str, shift: bool) -> bool {
    !matches!(code, "" | "Slash" | "NumpadDivide") && key == "/" && shift
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        let us = combos_for_layout(|code| match code {
            "Slash" => Some("/".into()),
            "Quote" => Some("'".into()),
            _ => Some("a".into()),
        });
        assert_eq!((us.keyboard_shortcuts_overlay, &*us.start_dm_call.key), (default_overlay_combo(), "'"));
        let danish = combos_for_layout(|code| Some(if code == "Quote" { "ø" } else { "a" }.into()));
        assert_eq!((danish.keyboard_shortcuts_overlay, &*danish.start_dm_call.key), (shifted_slash_overlay_combo(), "ø"));
        assert_eq!(combos_for_layout(|_| None).start_dm_call, default_start_dm_call_combo());
    }
}
