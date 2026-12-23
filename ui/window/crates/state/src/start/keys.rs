// SPDX-License-Identifier: AGPL-3.0-or-later

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    crate::input::input_keybind::input_keybind().start();
}
