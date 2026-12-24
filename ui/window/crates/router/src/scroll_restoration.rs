// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/components/router/ScrollRestoration.ts

//! Only the way with `window.navigation`: the window always runs in a Chromium that has it.

use crate::browser_navigation::browser_navigation;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use view::{dom, Frame, Listener};

thread_local! {
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
    static PLACES: RefCell<HashMap<String, (f64, f64)>> = RefCell::default();
    static FRAME: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

fn key() -> Option<String> {
    browser_navigation()?.entry_id()
}

pub fn install_scroll_restoration() {
    if INSTALLED.replace(true) {
        return;
    }
    if let Ok(history) = dom::window().history() {
        let _ = history.set_scroll_restoration(web_sys::ScrollRestoration::Manual);
    }
    let Some(navigation) = browser_navigation() else { return };
    Listener::new(navigation.target(), "navigate", |_: web_sys::Event| {
        let window = dom::window();
        if let (Some(key), Ok(x), Ok(y)) = (key(), window.scroll_x(), window.scroll_y()) {
            PLACES.with(|places| places.borrow_mut().insert(key, (x, y)));
        }
    })
    .forever();
    Listener::new(navigation.target(), "navigatesuccess", |_: web_sys::Event| {
        let place = key().and_then(|key| PLACES.with(|places| places.borrow().get(&key).copied()));
        if let Some((x, y)) = place {
            let frame = Frame::next(move |_| dom::window().scroll_to_with_x_and_y(x, y));
            FRAME.with(|kept| kept.replace(Some(frame)));
        }
    })
    .forever();
}
