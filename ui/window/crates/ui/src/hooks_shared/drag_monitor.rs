// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for the monitor and actions of react-dnd's manager (`useDragDropManager`)
//! until `ui-base::dnd` has them: the same questions, answered as if nothing were dragged.

use view::Cleanup;

/// `getMonitor().isDragging()`.
pub fn is_dragging() -> bool {
    false
}

/// `getMonitor().getClientOffset()`: where the pointer is, x and y.
pub fn client_offset() -> Option<(f64, f64)> {
    None
}

/// `subscribeToOffsetChange` and `subscribeToStateChange`.
pub fn subscribe(changed: impl Fn() + 'static) -> Cleanup {
    drop(changed);
    Cleanup::NONE
}

/// `getActions().endDrag()`.
pub fn end_drag() {}
