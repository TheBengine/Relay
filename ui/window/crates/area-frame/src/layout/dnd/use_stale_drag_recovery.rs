// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/useStaleDragRecovery.ts

use ui::hooks_shared::drag_monitor;
use view::prelude::*;

/// A drag whose end the browser never told ends at the next press.
pub fn use_stale_drag_recovery(active: bool) {
    use_effect(active, move || {
        active.then(|| {
            Listener::with(&dom::window(), "pointerdown", Listen::CAPTURE, |_: web::Event| {
                if drag_monitor::is_dragging() {
                    drag_monitor::end_drag();
                }
            })
        })
    });
}
