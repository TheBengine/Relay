// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/overlay/DismissGuard.ts

use std::cell::RefCell;
use view::prelude::*;

thread_local! {
    static LAST: RefCell<Option<web::Node>> = const { RefCell::new(None) };
}

/// Remembers where the pointer last went down. Called once, when the window starts.
pub fn install() {
    for kind in ["mousedown", "touchstart", "pointerdown"] {
        Listener::with(&dom::document(), kind, Listen::CAPTURE, |event: web::Event| {
            LAST.set(event.target().and_then(|target| target.dyn_into().ok()));
        })
        .forever();
    }
}

/// A selection dragged out of a window ends outside of it; that must not close the window.
pub fn was_pointer_down_inside(container: Option<&web::Element>) -> bool {
    LAST.with_borrow(|last| container.is_some_and(|container| last.is_some() && container.contains(last.as_ref())))
}
