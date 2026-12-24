// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/utils/KeyboardUtils.ts

pub use ui_base::utils::keyboard_utils::is_keyboard_activation_key;
use view::prelude::*;

pub fn stop_propagation_on_enter_space(e: KeyboardEvent) {
    if is_keyboard_activation_key(&e.key()) {
        e.stop_propagation();
    }
}
