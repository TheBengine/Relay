// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/window/state/LiveResize.ts

use view::prelude::*;

const LIVE_RESIZE_CLASS: &str = "window-live-resizing";

rx::store!(fn resizing() -> Obs<bool> = Obs::new(false););

/// Whether the user is pulling at the edge of the window. Followed by who reads it while rendering.
pub fn is_live_resizing() -> bool {
    resizing().get()
}

/// For whoever hears it from the operating system; Relay's window does not tell so far.
pub fn set_live_resizing(active: bool) {
    if resizing().get_untracked() == active {
        return;
    }
    if let Some(root) = dom::document().document_element() {
        let _ = root.class_list().toggle_with_force(LIVE_RESIZE_CLASS, active);
    }
    resizing().set(active);
}
