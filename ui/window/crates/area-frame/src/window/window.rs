// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/window/state/Window.ts

use js_sys::Date;
use std::cell::Cell;
use view::prelude::*;

pub struct WindowState {
    focused: Obs<bool>,
    visible: Obs<bool>,
    size: Obs<(f64, f64)>,
    last_focused_at: Cell<f64>,
}

fn window_size() -> (f64, f64) {
    let side = |side: Result<JsValue, JsValue>| side.ok().and_then(|side| side.as_f64()).unwrap_or(0.0);
    (side(dom::window().inner_width()), side(dom::window().inner_height()))
}

rx::store! {
    pub fn window() -> WindowState = WindowState {
        focused: Obs::new(dom::document().has_focus().unwrap_or(false)),
        visible: Obs::new(!dom::document().hidden()),
        size: Obs::new(window_size()),
        last_focused_at: Cell::new(Date::now()),
    };
}

impl WindowState {
    pub fn is_focused(&self) -> bool {
        self.focused.get()
    }
    /// The window can be seen, whether or not it is in front.
    pub fn on_screen(&self) -> bool {
        self.visible.get()
    }
    pub fn size(&self) -> (f64, f64) {
        self.size.get()
    }
    pub fn last_focused_at(&self) -> f64 {
        self.last_focused_at.get()
    }

    // features/window/commands/WindowCommands.ts; what else follows the focus follows this store.
    pub fn set_focused(&self, focused: bool) {
        if focused && !self.focused.get_untracked() {
            self.last_focused_at.set(Date::now());
        }
        self.focused.set(focused);
    }
    pub fn set_visible(&self, visible: bool) {
        self.visible.set(visible);
    }
    pub fn update_size(&self) {
        self.size.set(window_size());
    }
}
