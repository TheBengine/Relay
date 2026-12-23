// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/KeyboardDragMode.ts

use std::cell::Cell;

thread_local! {
    static KEYBOARD_DRAG_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub fn set_keyboard_drag_active(active: bool) {
    KEYBOARD_DRAG_ACTIVE.set(active);
}

/// Whether something is dragged with the keyboard: then there is no pointer to go by.
pub fn is_keyboard_drag_active() -> bool {
    KEYBOARD_DRAG_ACTIVE.get()
}
