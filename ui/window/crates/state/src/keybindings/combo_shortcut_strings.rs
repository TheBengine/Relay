// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/ComboShortcutStrings.ts

use crate::input::keyboard_shortcut_layout_utils::should_prefer_layout_key;
use ui::keybind_hint::keybind_utils::letter_or_digit;
use ui::keybind_hint::KeyCombo;

fn key_for_combokeys(raw: &str) -> String {
    let known = match raw {
        " " | "Space" | "Spacebar" => "space",
        "Escape" | "Esc" => "esc",
        "ArrowUp" => "up",
        "ArrowDown" => "down",
        "ArrowLeft" => "left",
        "ArrowRight" => "right",
        "Break" => "pause",
        "Clear" => "numlock",
        "ContextMenu" => "menu",
        "Slash" => "/",
        "Semicolon" => ";",
        "Period" => ".",
        "Comma" => ",",
        "Quote" => "'",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backquote" => "`",
        "Backslash" => "\\",
        _ => return letter_or_digit(raw).unwrap_or(raw).to_lowercase(),
    };
    known.to_owned()
}

fn combo_to_combokeys_string(combo: &KeyCombo, by_code: bool) -> Option<String> {
    let code = combo.code.as_deref().unwrap_or("");
    let raw = if by_code || combo.key.is_empty() { code } else { &combo.key };
    if combo.modifier_only || raw.is_empty() {
        return None;
    }
    let held = [
        (combo.ctrl, "ctrl+"),
        (combo.ctrl_or_meta && !combo.ctrl, "mod+"),
        (combo.meta && !combo.ctrl_or_meta, "meta+"),
        (combo.shift, "shift+"),
        (combo.alt, "alt+"),
    ];
    let held: String = held.iter().filter(|(held, _)| *held).map(|(_, name)| *name).collect();
    Some(held + &key_for_combokeys(raw))
}

/// How the library `combokeys` calls a combination.
pub fn combo_to_combokeys_strings(combo: &KeyCombo) -> Vec<String> {
    let mut shortcuts: Vec<String> = combo_to_combokeys_string(combo, false).into_iter().collect();
    if combo.code.as_ref().is_some_and(|code| !code.is_empty()) && !should_prefer_layout_key(combo) {
        shortcuts.extend(combo_to_combokeys_string(combo, true).filter(|by_code| !shortcuts.contains(by_code)));
    }
    shortcuts
}
