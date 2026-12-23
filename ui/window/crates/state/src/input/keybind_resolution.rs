// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/KeybindResolution.ts

use super::input_keybind::{CustomKeybindEntry, KeybindConfig};
use super::keybind_commands::KeybindCommand;
use std::collections::HashSet;
use ui::keybind_hint::KeyCombo;

pub fn key_combo_has_trigger_input(combo: &KeyCombo) -> bool {
    combo.has_key() || combo.mouse_button.is_some() || combo.gamepad_button.is_some()
}

pub fn is_builtin_disable_marker(entry: &CustomKeybindEntry) -> bool {
    entry.action.is_some() && entry.combo.enabled == Some(false)
}

pub fn is_active_custom_keybind(entry: &CustomKeybindEntry) -> bool {
    entry.action.is_some() && entry.enabled && !is_builtin_disable_marker(entry) && key_combo_has_trigger_input(&entry.combo)
}

pub fn get_suppressed_builtin_actions(customs: &[CustomKeybindEntry]) -> HashSet<KeybindCommand> {
    let counts = |entry: &&CustomKeybindEntry| is_builtin_disable_marker(entry) || is_active_custom_keybind(entry);
    customs.iter().filter(counts).filter_map(CustomKeybindEntry::command).collect()
}

pub fn get_active_combos_for_resolved_action(fallback: Option<&KeybindConfig>, customs: &[CustomKeybindEntry]) -> Vec<KeyCombo> {
    let active: Vec<KeyCombo> = customs.iter().filter(|e| is_active_custom_keybind(e)).map(|e| e.combo.clone()).collect();
    if !active.is_empty() || customs.iter().any(is_builtin_disable_marker) {
        return active;
    }
    let fallback = fallback.filter(|fallback| !fallback.informational_only && key_combo_has_trigger_input(&fallback.combo));
    fallback.map(|fallback| fallback.combo.clone()).into_iter().collect()
}

pub fn get_display_keybind_for_resolved_action(base: &KeybindConfig, customs: &[CustomKeybindEntry]) -> KeybindConfig {
    let mut shown = base.clone();
    if let Some(first) = customs.iter().find(|entry| is_active_custom_keybind(entry)) {
        shown.combo = first.combo.clone();
    } else if customs.iter().any(is_builtin_disable_marker) {
        shown.combo = KeyCombo::default();
    }
    shown
}
