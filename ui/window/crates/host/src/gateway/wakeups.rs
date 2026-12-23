// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/GatewayResumeListenerOwner.ts

//! Moments at which the connection may have died without anybody noticing.

#[cfg(target_arch = "wasm32")]
pub(super) fn watch() {
    use super::connection;
    use std::cell::Cell;
    use view::dom::window;
    use view::Listener;
    use web_sys::{Event, VisibilityState};

    thread_local!(static WATCHING: Cell<bool> = const { Cell::new(false) });
    if WATCHING.replace(true) {
        return;
    }
    Listener::new(&window(), "online", |_: Event| connection().probe("online", true)).forever();
    if let Some(document) = window().document() {
        let page = document.clone();
        Listener::new(&document, "visibilitychange", move |_: Event| {
            if page.visibility_state() == VisibilityState::Visible {
                connection().probe("visibilitychange", false);
            }
        })
        .forever();
    }
    Listener::new(&window(), "pageshow", |event: Event| {
        let kept = js_sys::Reflect::get(&event, &"persisted".into());
        if kept.is_ok_and(|kept| kept.is_truthy()) {
            connection().force_reconnect("pageshow-bfcache");
        } else {
            connection().probe("pageshow", false);
        }
    })
    .forever();
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn watch() {}
