// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ImageCacheUtils.ts: `ImageRecovery`

use super::image_cache_utils::{has_image, load_image, peek, CallOff, IMAGE_RETRY_INITIAL_DELAY_MS};
use js_sys::Date;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use view::prelude::*;

const IMAGE_RECOVERY_ATTENTION_WAKE_INTERVAL_MS: f64 = 15_000.0;

type Waiter = Rc<dyn Fn()>;

/// One picture that failed and is wanted.
struct Recovery {
    src: Str,
    waiters: RefCell<Vec<Waiter>>,
    timer: RefCell<Option<Timer>>,
    cancel_load: RefCell<Option<CallOff>>,
}

thread_local! {
    static RECOVERIES: RefCell<HashMap<Str, Rc<Recovery>>> = RefCell::default();
    static LISTENING: Cell<bool> = const { Cell::new(false) };
    static LAST_WAKE: Cell<f64> = const { Cell::new(f64::NEG_INFINITY) };
}

fn known(src: &str) -> Option<Rc<Recovery>> {
    RECOVERIES.with(|all| all.borrow().get(src).cloned())
}

pub(super) fn wait_for(src: &str, waiter: Waiter) -> CallOff {
    let recovery = known(src).unwrap_or_else(|| {
        listen_for_attention();
        let recovery = Rc::new(Recovery {
            src: src.to_owned().into(),
            waiters: RefCell::default(),
            timer: RefCell::default(),
            cancel_load: RefCell::default(),
        });
        RECOVERIES.with(|all| all.borrow_mut().insert(recovery.src.clone(), recovery.clone()));
        recovery
    });
    recovery.waiters.borrow_mut().push(waiter.clone());
    if recovery.timer.borrow().is_none() && recovery.cancel_load.borrow().is_none() {
        recovery.attempt();
    }
    Box::new(move || {
        recovery.waiters.borrow_mut().retain(|known| !Rc::ptr_eq(known, &waiter));
        if recovery.waiters.borrow().is_empty() {
            recovery.stop();
        }
    })
}

/// The picture is there.
pub(super) fn resolve(src: &str) {
    let Some(recovery) = known(src) else { return };
    let waiters = recovery.waiters.take();
    recovery.stop();
    waiters.iter().for_each(|waiter| waiter());
}

impl Recovery {
    fn is_current(self: &Rc<Self>) -> bool {
        known(&self.src).is_some_and(|recovery| Rc::ptr_eq(&recovery, self))
    }

    fn clear_work(&self) {
        if let Some(timer) = self.timer.take() {
            // It may be the one that is running.
            view::queue_microtask(move || drop(timer));
        }
        if let Some(cancel) = self.cancel_load.take() {
            cancel();
        }
    }

    fn stop(self: &Rc<Self>) {
        self.clear_work();
        if self.is_current() {
            RECOVERIES.with(|all| all.borrow_mut().remove(&self.src));
        }
    }

    fn schedule(self: &Rc<Self>) {
        if !self.is_current() {
            return;
        }
        let cooling = peek(&self.src).filter(|entry| entry.is_cooling_down());
        let delay = cooling.map_or(IMAGE_RETRY_INITIAL_DELAY_MS, |entry| entry.failed_until.get() - Date::now());
        let recovery = self.clone();
        *self.timer.borrow_mut() = Some(Timer::after(delay as i32, move || recovery.attempt()));
    }

    fn attempt(self: &Rc<Self>) {
        self.clear_work();
        if has_image(&self.src) {
            return resolve(&self.src);
        }
        if peek(&self.src).is_some_and(|entry| entry.is_cooling_down()) {
            return self.schedule();
        }
        let (recovery, settled) = (self.clone(), Rc::new(Cell::new(false)));
        let cancel = load_image(
            &self.src,
            with!((settled) move || settled.set(true)),
            with!((recovery, settled) move || {
                settled.set(true);
                recovery.cancel_load.take();
                recovery.schedule();
            }),
        );
        if !settled.get() {
            *self.cancel_load.borrow_mut() = Some(cancel);
        }
    }
}

fn wake() {
    let all: Vec<_> = RECOVERIES.with(|all| all.borrow().values().cloned().collect());
    for recovery in all {
        let entry = peek(&recovery.src);
        if recovery.cancel_load.borrow().is_some() {
            if let Some(entry) = entry {
                entry.expedite();
            }
            continue;
        }
        if let Some(entry) = entry.filter(|entry| !entry.is_load_in_flight()) {
            entry.failed_until.set(0.0);
        }
        recovery.attempt();
    }
}

/// Somebody looks at the window again.
fn wake_on_attention() {
    let now = Date::now();
    if now - LAST_WAKE.get() < IMAGE_RECOVERY_ATTENTION_WAKE_INTERVAL_MS {
        return;
    }
    LAST_WAKE.set(now);
    wake();
}

fn listen_for_attention() {
    if LISTENING.replace(true) {
        return;
    }
    Listener::new(&dom::window(), "online", |_: web::Event| wake()).forever();
    Listener::new(&dom::window(), "focus", |_: web::Event| wake_on_attention()).forever();
    Listener::new(&dom::document(), "visibilitychange", |_: web::Event| {
        if dom::document().visibility_state() == web::VisibilityState::Visible {
            wake_on_attention();
        }
    })
    .forever();
}
