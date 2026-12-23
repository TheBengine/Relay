// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tooltip/TooltipScrollCoordinator.ts

use crate::utils::js::now;
use crate::utils::later;
use std::cell::{Cell, RefCell};
use view::prelude::*;

const SUPPRESS_MS: f64 = 120.0;

thread_local! {
    static LAST_SCROLL: Cell<f64> = const { Cell::new(0.0) };
    static NEXT: Cell<u32> = const { Cell::new(0) };
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
    static FRAME: RefCell<Option<Frame>> = const { RefCell::new(None) };
    static HIDE: RefCell<Vec<(u32, Callback)>> = const { RefCell::new(Vec::new()) };
}

fn scrolled(_: web::Event) {
    LAST_SCROLL.set(now());
    if FRAME.with_borrow(Option::is_some) {
        return;
    }
    let frame = Frame::next(|_| {
        later(FRAME.take());
        let all: Vec<Callback> = HIDE.with_borrow(|all| all.iter().map(|(_, hide)| hide.clone()).collect());
        all.iter().for_each(Callback::run);
    });
    FRAME.set(Some(frame));
}

/// How long none may open yet after something was scrolled.
pub fn tooltip_scroll_suppress_remaining_ms() -> f64 {
    match LAST_SCROLL.get() {
        last if last <= 0.0 => 0.0,
        last => (SUPPRESS_MS - (now() - last)).max(0.0),
    }
}

/// Runs `hide` in the frame after anything on the page was scrolled, until what it answers is called.
pub fn on_tooltip_scroll_hide(hide: Callback) -> impl FnOnce() + 'static {
    let id = NEXT.replace(NEXT.get() + 1);
    HIDE.with_borrow_mut(|all| all.push((id, hide)));
    if LISTENER.with_borrow(Option::is_none) {
        let how = Listen { capture: true, passive: Some(true), once: false };
        LISTENER.set(Some(Listener::with(&dom::document(), "scroll", how, scrolled)));
    }
    move || {
        HIDE.with_borrow_mut(|all| all.retain(|(known, _)| *known != id));
        if HIDE.with_borrow(Vec::is_empty) {
            later((LISTENER.take(), FRAME.take()));
        }
    }
}
