// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/utils/KeyboardUtils.ts, KeybindComboUtils.ts, GamepadButtonUtils.ts and TextEntryElementPolicy.ts

use ui::keybind_hint::KeyCombo;

pub fn is_keyboard_activation_key(key: &str) -> bool {
    matches!(key, "Enter" | " " | "Space" | "Spacebar")
}

/// `stopPropagationOnEnterSpace`
pub fn stop_propagation_on_enter_space(event: &view::web::KeyboardEvent) {
    if is_keyboard_activation_key(&event.key()) {
        event.stop_propagation();
    }
}

pub fn is_keybind_modifier_key(key: &str) -> bool {
    matches!(key, "Shift" | "Control" | "Alt" | "AltGraph" | "Meta")
}

/// Whether both are the same keys, whatever else is set.
pub fn combos_loose_equal(a: Option<&KeyCombo>, b: Option<&KeyCombo>) -> bool {
    let keys = |combo: &KeyCombo| KeyCombo {
        code: combo.code.clone().filter(|code| !code.is_empty()),
        global: None,
        enabled: None,
        ..combo.clone()
    };
    a.map(keys) == b.map(keys)
}

