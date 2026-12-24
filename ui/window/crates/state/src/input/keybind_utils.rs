// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/utils/KeybindUtils.ts

//! How a combination is written in the settings and told to a screen reader.

use base::{tr, Str};
use ui::keybind_hint::keybind_utils::{
    format_primary_key_symbol, get_primary_key_for_combo_display, is_alt_key_name, is_control_key_name, is_meta_key_name,
    is_primary_key_already_represented_by_modifier, is_shift_key_name, letter_or_digit,
};
use ui::keybind_hint::KeyCombo;

pub fn format_aria_key_shortcut(combo: &KeyCombo, mac: bool) -> Option<String> {
    let key = get_primary_key_for_combo_display(combo);
    if key.is_empty() || combo.mouse_button.is_some() || combo.gamepad_button.is_some() {
        return None;
    }
    let held = [
        (combo.ctrl || (combo.ctrl_or_meta && !mac), "Control"),
        (combo.meta || (combo.ctrl_or_meta && mac), "Meta"),
        (combo.alt, "Alt"),
        (combo.shift, "Shift"),
    ];
    let mut parts: Vec<String> = held.iter().filter(|(held, _)| *held).map(|(_, name)| (*name).to_owned()).collect();
    if !is_primary_key_already_represented_by_modifier(combo) {
        parts.push(match key {
            " " | "Spacebar" => "Space".to_owned(),
            key => match letter_or_digit(key) {
                Some(key) => key.to_owned(),
                None if base::text::utf16_len(key) == 1 => key.to_uppercase(),
                None => key.to_owned(),
            },
        });
    }
    Some(parts.join("+"))
}

fn format_mouse_button(button: i32) -> Str {
    match button {
        0 => tr!("Left mouse button"),
        1 => tr!("Middle mouse button"),
        2 => tr!("Right mouse button"),
        3 => tr!("Mouse back button"),
        4 => tr!("Mouse forward button"),
        _ => tr!("Mouse button {button}", button),
    }
}

fn format_gamepad_button(button: u32) -> Str {
    let name = match button {
        0 => "Gamepad A / Cross",
        1 => "Gamepad B / Circle",
        2 => "Gamepad X / Square",
        3 => "Gamepad Y / Triangle",
        4 => "Gamepad left bumper",
        5 => "Gamepad right bumper",
        6 => "Gamepad left trigger",
        7 => "Gamepad right trigger",
        8 => "Gamepad Back / Select",
        9 => "Gamepad Start / Options",
        10 => "Gamepad left stick click",
        11 => "Gamepad right stick click",
        12 => "Gamepad D-pad up",
        13 => "Gamepad D-pad down",
        14 => "Gamepad D-pad left",
        15 => "Gamepad D-pad right",
        16 => "Gamepad Guide",
        _ => return tr!("Gamepad button {button}", button),
    };
    name.into()
}

fn format_both_sides_modifier(combo: &KeyCombo, mac: bool) -> Option<Vec<Str>> {
    let name = |symbol, name| if mac { symbol } else { name };
    let key_name = match combo {
        KeyCombo { shift: true, .. } => "Shift",
        KeyCombo { ctrl: true, .. } => name("⌃", "Ctrl"),
        KeyCombo { ctrl_or_meta: true, .. } => name("⌘", "Ctrl"),
        KeyCombo { alt: true, .. } => name("⌥", "Alt"),
        KeyCombo { meta: true, .. } => name("⌘", "Win"),
        _ => return None,
    };
    Some(vec![tr!("Left {keyName}", keyName = key_name), tr!("Right {keyName}", keyName = key_name)])
}

pub fn format_key_combo(combo: &KeyCombo, mac: bool) -> String {
    format_key_combo_parts(combo, mac).join(" + ")
}

pub fn format_key_combo_parts(combo: &KeyCombo, mac: bool) -> Vec<Str> {
    if combo.modifier_only && combo.both_sides {
        if let Some(parts) = format_both_sides_modifier(combo, mac) {
            return parts;
        }
    }
    let held = [
        (combo.ctrl, "⌃", "Ctrl"),
        (combo.ctrl_or_meta && !combo.ctrl, "⌘", "Ctrl"),
        (combo.meta && !combo.ctrl_or_meta, "⌘", "Win"),
        (combo.shift, "⇧", "Shift"),
        (combo.alt, "⌥", "Alt"),
    ];
    let mut parts: Vec<Str> =
        held.iter().filter(|(held, ..)| *held).map(|(_, symbol, name)| if mac { *symbol } else { *name }.into()).collect();
    if let Some(button) = combo.mouse_button {
        parts.push(format_mouse_button(button));
        return parts;
    }
    if let Some(button) = combo.gamepad_button {
        parts.push(format_gamepad_button(button));
        return parts;
    }
    let key = get_primary_key_for_combo_display(combo);
    let is_modifier = is_shift_key_name(key) || is_control_key_name(key) || is_alt_key_name(key) || is_meta_key_name(key);
    if is_primary_key_already_represented_by_modifier(combo) || (combo.modifier_only && is_modifier && !parts.is_empty()) {
        return parts;
    }
    let symbol = format_primary_key_symbol(key, mac);
    if !symbol.is_empty() {
        parts.push(symbol);
    }
    parts
}
