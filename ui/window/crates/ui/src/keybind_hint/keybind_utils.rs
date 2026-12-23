// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/utils/KeybindUtils.ts: what a key cap needs. How the
// settings write a combination (formatKeyCombo, formatAriaKeyShortcut) is in state::input::keybind_utils.

use base::tr;
use serde::{Deserialize, Serialize};
use view::Str;

/// `KeyCombo` of InputKeybind.ts, also as it is stored.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeyCombo {
    pub key: Str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<Str>,
    #[serde(skip_serializing_if = "is_false")]
    pub ctrl_or_meta: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub ctrl: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub alt: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub shift: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub meta: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mouse_button: Option<i32>,
    #[serde(skip_serializing_if = "is_false")]
    pub modifier_only: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub both_sides: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamepad_button: Option<u32>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl KeyCombo {
    pub fn has_key(&self) -> bool {
        !self.key.is_empty() || self.code.as_ref().is_some_and(|code| !code.is_empty())
    }
}

pub fn is_shift_key_name(key: &str) -> bool {
    matches!(key, "Shift" | "ShiftLeft" | "ShiftRight")
}
pub fn is_control_key_name(key: &str) -> bool {
    matches!(key, "Control" | "ControlLeft" | "ControlRight")
}
pub fn is_alt_key_name(key: &str) -> bool {
    matches!(key, "Alt" | "AltLeft" | "AltRight")
}
pub fn is_meta_key_name(key: &str) -> bool {
    matches!(key, "Meta" | "MetaLeft" | "MetaRight")
}

/// `KeyA` is `A`, `Digit1` is `1`.
pub fn letter_or_digit(key: &str) -> Option<&str> {
    let one = |start, is: fn(&u8) -> bool| key.strip_prefix(start).filter(|rest| rest.len() == 1 && rest.bytes().all(|c| is(&c)));
    one("Key", u8::is_ascii_uppercase).or_else(|| one("Digit", u8::is_ascii_digit))
}

pub fn get_primary_key_for_combo_display(combo: &KeyCombo) -> &str {
    let code = combo.code.as_deref().unwrap_or("");
    if code.starts_with("Numpad") || combo.key.is_empty() {
        code
    } else {
        &combo.key
    }
}

pub fn is_primary_key_already_represented_by_modifier(combo: &KeyCombo) -> bool {
    match get_primary_key_for_combo_display(combo) {
        key if is_shift_key_name(key) => combo.shift,
        key if is_control_key_name(key) => combo.ctrl || combo.ctrl_or_meta,
        key if is_alt_key_name(key) => combo.alt,
        key if is_meta_key_name(key) => combo.meta || combo.ctrl_or_meta,
        _ => false,
    }
}

fn format_numpad_key(key: &str, mac: bool) -> Option<Str> {
    let key_name = match key.strip_prefix("Numpad")? {
        "Enter" if mac => "⏎",
        "Enter" => "Enter",
        "Decimal" => ".",
        "Add" => "+",
        "Subtract" => "-",
        "Multiply" => "*",
        "Divide" => "/",
        "Equal" => "=",
        "Comma" => ",",
        digit if digit.len() == 1 && digit.bytes().all(|c| c.is_ascii_digit()) => digit,
        _ => return None,
    };
    Some(tr!("Numpad {keyName}", keyName = key_name))
}

pub fn format_primary_key_symbol(key: &str, mac: bool) -> Str {
    let for_mac = |symbol, name| if mac { symbol } else { name };
    let known = match key {
        " " | "Spacebar" | "Space" => "Space",
        key if is_shift_key_name(key) => for_mac("⇧", "Shift"),
        key if is_control_key_name(key) => for_mac("⌃", "Ctrl"),
        key if is_alt_key_name(key) => for_mac("⌥", "Alt"),
        key if is_meta_key_name(key) => for_mac("⌘", "Win"),
        "ArrowUp" => "▲",
        "ArrowDown" => "▼",
        "ArrowLeft" => "◀",
        "ArrowRight" => "▶",
        "Escape" => "Esc",
        "Backspace" => "⌫",
        "Enter" | "Return" => for_mac("⏎", "Enter"),
        "Tab" => "Tab",
        "Backquote" => "`",
        "Quote" => "'",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "LaunchApp1" => "Launch app 1",
        "LaunchApp2" => "Launch app 2",
        "PageUp" => "Page up",
        "PageDown" => "Page down",
        "PrintScreen" => "Print screen",
        "ScrollLock" => "Scroll lock",
        "Pause" | "Break" => "Pause / Break",
        "NumLock" => "Num lock",
        "ContextMenu" => "Menu",
        "AudioVolumeMute" => "Volume mute",
        "AudioVolumeDown" => "Volume down",
        "AudioVolumeUp" => "Volume up",
        "MediaTrackNext" => "Media next",
        "MediaTrackPrevious" => "Media previous",
        "MediaStop" => "Media stop",
        "MediaPlayPause" => "Media play/pause",
        "BrowserBack" => "Browser back",
        "BrowserForward" => "Browser forward",
        "BrowserRefresh" => "Browser refresh",
        "BrowserStop" => "Browser stop",
        "BrowserSearch" => "Browser search",
        "BrowserFavorites" => "Browser favourites",
        "BrowserHome" => "Browser home",
        "LaunchMail" => "Launch mail",
        "LaunchMediaPlayer" => "Launch media",
        "WakeUp" => "Wake up",
        "NonConvert" => "Non-convert",
        "KanaMode" => "Kana",
        "IntlBackslash" => "Intl \\",
        "IntlRo" => "Intl Ro",
        "IntlYen" => "Intl Yen",
        _ => {
            if let Some(numpad) = format_numpad_key(key, mac) {
                return numpad;
            }
            // Home, End, Insert, Delete, Power, Sleep, Convert are called what they are.
            let one = base::text::utf16_len(key) == 1;
            return letter_or_digit(key).map_or_else(|| if one { key.to_uppercase() } else { key.to_owned() }, str::to_owned).into();
        }
    };
    known.into()
}
