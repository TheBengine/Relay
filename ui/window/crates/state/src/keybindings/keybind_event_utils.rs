// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/KeybindEventUtils.ts

use crate::input::input_keybind::{platform, EditableFocusShortcutBehavior, KeybindConfig};
use crate::input::keyboard_shortcut_layout_utils::should_prefer_layout_key;
use base::text::utf16_len;
use ui::keybind_hint::KeyCombo;

/// What counts of a `KeyboardEvent`.
#[derive(Clone, Debug, Default)]
pub struct KeyPress {
    pub key: String,
    pub code: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    pub repeat: bool,
    /// `getModifierState('AltGraph')`
    pub alt_graph: bool,
}
impl From<&view::web::KeyboardEvent> for KeyPress {
    fn from(event: &view::web::KeyboardEvent) -> Self {
        Self {
            key: event.key(),
            code: event.code(),
            ctrl: event.ctrl_key(),
            alt: event.alt_key(),
            shift: event.shift_key(),
            meta: event.meta_key(),
            repeat: event.repeat(),
            alt_graph: event.get_modifier_state("AltGraph"),
        }
    }
}

/// What is held while a key or button goes down.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}
impl From<&view::web::KeyboardEvent> for Held {
    fn from(event: &view::web::KeyboardEvent) -> Self {
        Self { ctrl: event.ctrl_key(), alt: event.alt_key(), shift: event.shift_key(), meta: event.meta_key() }
    }
}
impl From<&view::web::MouseEvent> for Held {
    fn from(event: &view::web::MouseEvent) -> Self {
        Self { ctrl: event.ctrl_key(), alt: event.alt_key(), shift: event.shift_key(), meta: event.meta_key() }
    }
}

/// `comboModifiersMatch`: for buttons and held keys. Others than the combination's may be held too.
pub fn combo_modifiers_match(combo: &KeyCombo, held: Held) -> bool {
    let main = if platform().mac { held.meta } else { held.ctrl };
    (!combo.ctrl_or_meta || main)
        && (!combo.ctrl || held.ctrl)
        && (!combo.meta || held.meta)
        && (!combo.alt || held.alt)
        && (!combo.shift || held.shift)
}

pub fn normalize_keyboard_shortcut_key(key: &str) -> String {
    match key {
        " " => "space".to_owned(),
        "Break" => "pause".to_owned(),
        key => key.to_lowercase(),
    }
}

fn is_ascii_letter(key: &str) -> bool {
    key.len() == 1 && key.bytes().all(|c| c.is_ascii_alphabetic())
}

fn is_printable_non_letter_shortcut_key(key: &str) -> bool {
    utf16_len(key) == 1 && !is_ascii_letter(key)
}

fn latin_key_code(key: &str) -> Option<String> {
    if is_ascii_letter(key) {
        return Some(format!("Key{}", key.to_ascii_uppercase()));
    }
    (key.len() == 1 && key.bytes().all(|c| c.is_ascii_digit())).then(|| format!("Digit{key}"))
}

fn is_non_ascii_layout_key(key: &str) -> bool {
    utf16_len(key) == 1 && key.chars().all(|c| c as u32 > 0x7f)
}

fn is_combo_modifier_key(combo: &KeyCombo, press: &KeyPress, mac: bool) -> bool {
    let (key, code) = (press.key.as_str(), press.code.as_str());
    let ctrl = combo.ctrl || (combo.ctrl_or_meta && !mac);
    let meta = combo.meta || (combo.ctrl_or_meta && mac);
    (ctrl && (key == "Control" || matches!(code, "ControlLeft" | "ControlRight")))
        || (meta && (matches!(key, "Meta" | "OS") || matches!(code, "MetaLeft" | "MetaRight")))
        || (combo.alt && (key == "Alt" || matches!(code, "AltLeft" | "AltRight")))
        || (combo.shift && (key == "Shift" || matches!(code, "ShiftLeft" | "ShiftRight")))
}

/// Whether it is the combination's key, whatever is held with it.
pub fn trigger_matches_combo(combo: &KeyCombo, press: &KeyPress, mac: bool) -> bool {
    if combo.modifier_only {
        return is_combo_modifier_key(combo, press, mac);
    }
    let code = combo.code.as_deref().unwrap_or("");
    let same_key = |expected: &str| normalize_keyboard_shortcut_key(&press.key) == normalize_keyboard_shortcut_key(expected);
    if should_prefer_layout_key(combo) {
        if same_key(&combo.key) {
            return true;
        }
        let has_command_modifier = combo.ctrl || combo.ctrl_or_meta || combo.alt || combo.meta;
        if has_command_modifier && is_non_ascii_layout_key(&press.key) && latin_key_code(&combo.key).as_ref() == Some(&press.code) {
            return true;
        }
        return mac && !code.is_empty() && press.code == code && combo.ctrl_or_meta && combo.alt;
    }
    if !code.is_empty() {
        return press.code == code;
    }
    !combo.key.is_empty() && same_key(&combo.key)
}

pub fn matches_combo(combo: &KeyCombo, press: &KeyPress, mac: bool) -> bool {
    if combo.both_sides || !combo.has_key() {
        return false;
    }
    if press.ctrl != (combo.ctrl || (combo.ctrl_or_meta && !mac))
        || press.meta != (combo.meta || (combo.ctrl_or_meta && mac))
        || press.alt != combo.alt
        || (!mac && press.ctrl && press.alt && press.alt_graph)
        || !trigger_matches_combo(combo, press, mac)
    {
        return false;
    }
    // A sign may need Shift on this keyboard.
    press.shift == combo.shift || (!combo.shift && is_printable_non_letter_shortcut_key(&combo.key))
}

pub fn starts_combo_press(combo: &KeyCombo, press: &KeyPress, mac: bool) -> bool {
    !press.repeat && matches_combo(combo, press, mac)
}

/// macOS does not tell of a key that is let go while Command is held.
pub fn can_recover_stale_mac_meta_press(combo: &KeyCombo, press: &KeyPress, mac: bool) -> bool {
    mac && combo.ctrl_or_meta && press.meta && starts_combo_press(combo, press, mac)
}

pub fn releases_combo_modifier(combo: &KeyCombo, press: &KeyPress, mac: bool) -> bool {
    !combo.modifier_only && combo.has_key() && is_combo_modifier_key(combo, press, mac)
}

pub fn is_text_editing_shortcut(press: &KeyPress) -> bool {
    if [press.ctrl, press.alt, press.meta].into_iter().filter(|held| *held).count() != 1 {
        return false;
    }
    (!press.alt && matches!(press.code.as_str(), "KeyV" | "KeyC" | "KeyX" | "KeyA" | "KeyZ" | "KeyY"))
        || matches!(press.key.as_str(), "ArrowLeft" | "ArrowRight" | "Backspace" | "Delete")
}

pub fn should_allow_local_shortcut_for_channel_textarea(entry: &KeybindConfig, text: impl FnOnce() -> String) -> bool {
    match entry.editable_focus_behavior {
        Some(EditableFocusShortcutBehavior::Allow) => true,
        Some(EditableFocusShortcutBehavior::AllowWhenEmpty) => text().trim().is_empty(),
        None => false,
    }
}
