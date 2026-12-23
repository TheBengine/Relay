// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/useStaleDragRecovery.ts

use super::dnd_core::report;
use super::use_drag_drop_manager;
use view::prelude::*;

/// A pointer that goes down while `active` means that the end of the last drag was missed.
pub fn use_stale_drag_recovery(active: bool) {
    let manager = use_drag_drop_manager();
    use_effect((active, manager.clone()), move || {
        active.then(|| {
            Listener::with(&dom::window(), "pointerdown", Listen::CAPTURE, move |_: web::Event| {
                if manager.get_monitor().is_dragging() {
                    report(manager.get_actions().end_drag());
                }
            })
        })
    });
}
