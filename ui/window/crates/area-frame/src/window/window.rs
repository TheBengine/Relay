// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/window/state/Window.ts

use view::prelude::*;

pub struct WindowState {
    focused: Obs<bool>,
}

rx::store! {
    pub fn window() -> WindowState = WindowState { focused: Obs::new(dom::document().has_focus().unwrap_or(false)) };
}

impl WindowState {
    pub fn is_focused(&self) -> bool {
        self.focused.get()
    }

    // features/window/commands/WindowCommands.ts; what else follows the focus follows this store.
    pub fn set_focused(&self, focused: bool) {
        self.focused.set(focused);
    }
}
