// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/utils/KeyboardUtils.ts

use view::prelude::*;

pub fn is_keyboard_activation_key(key: &str) -> bool {
    matches!(key, "Enter" | " " | "Space" | "Spacebar")
}

pub fn stop_propagation_on_enter_space(e: KeyboardEvent) {
    if is_keyboard_activation_key(&e.key()) {
        e.stop_propagation();
    }
}
