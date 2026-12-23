// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/DesktopWindowBehaviorUtils.ts (the rest speaks to Electron)

use view::prelude::*;
use view::web::{PointerEvent, Window};

const MIDDLE_MOUSE_BUTTON: i16 = 1;
const MIDDLE_MOUSE_BUTTONS_FLAG: u16 = 4;

fn is_editable(event: &web::Event) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<web::Element>().ok());
    let editable = r#"input, textarea, [contenteditable]:not([contenteditable="false"])"#;
    target.and_then(|target| target.closest(editable).ok().flatten()).is_some()
}

/// The middle button does not paste where nothing can be written. Until the listeners are dropped.
pub fn attach_middle_click_autoscroll_paste_guard(target: &Window) -> [Listener; 2] {
    ["pointerup", "pointermove"].map(|kind| {
        Listener::with(target, kind, Listen::CAPTURE, |event: PointerEvent| {
            let released = event.button() == MIDDLE_MOUSE_BUTTON && event.buttons() & MIDDLE_MOUSE_BUTTONS_FLAG == 0;
            if released && !is_editable(&event) {
                event.prevent_default();
            }
        })
    })
}
