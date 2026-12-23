// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageActionBarShiftKey.ts

use view::prelude::*;

/// Is Shift held? Watched from the first use on.
struct ShiftKey {
    is_pressed: rx::Obs<bool>,
}
rx::store!(fn shift_key() -> ShiftKey = watch(););

fn watch() -> ShiftKey {
    let set = |pressed: bool| shift_key().is_pressed.set(pressed);
    let window = dom::window();
    let capture = || Listen { capture: true, ..Default::default() };
    for (kind, pressed) in [("keydown", true), ("keyup", false)] {
        Listener::with(&window, kind, capture(), move |event: web::KeyboardEvent| {
            if event.key() == "Shift" {
                set(pressed);
            }
        })
        .forever();
    }
    Listener::new(&window, "blur", move |_: web::Event| set(false)).forever();
    Listener::new(&dom::document(), "visibilitychange", move |_: web::Event| {
        if dom::document().visibility_state() != web::VisibilityState::Visible {
            set(false);
        }
    })
    .forever();
    for kind in ["pointermove", "pointerdown", "pointerup"] {
        Listener::with(&window, kind, capture(), move |event: web::PointerEvent| set(event.shift_key())).forever();
    }
    ShiftKey { is_pressed: rx::Obs::new(false) }
}

pub fn use_shift_key(enabled: bool) -> bool {
    enabled && shift_key().is_pressed.get()
}
