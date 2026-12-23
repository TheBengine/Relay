// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/overlay/KeyedActionGuard.ts

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use view::prelude::*;

const RELEASE_DELAY_MS: i32 = 2000;

/// Keeps an action from beginning twice for the same key.
#[derive(Clone, Default)]
pub struct KeyedActionGuard(Rc<Inner>);

#[derive(Default)]
struct Inner {
    in_flight: RefCell<HashSet<Str>>,
    release_timers: RefCell<HashMap<Str, Timer>>,
}

impl KeyedActionGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// False while the key is in use.
    pub fn begin(&self, key: &str) -> bool {
        if self.0.in_flight.borrow().contains(key) {
            return false;
        }
        self.0.release_timers.borrow_mut().remove(key);
        self.0.in_flight.borrow_mut().insert(key.to_owned().into())
    }

    pub fn release(&self, key: &str) {
        self.0.release_timers.borrow_mut().remove(key);
        self.0.in_flight.borrow_mut().remove(key);
    }

    pub fn schedule_release(&self, key: &str) {
        let (guard, released) = (Rc::downgrade(&self.0), Str::from(key.to_owned()));
        let timer = Timer::after(RELEASE_DELAY_MS, with!((released) move || {
            let Some(guard) = guard.upgrade() else { return };
            guard.in_flight.borrow_mut().remove(&released);
            guard.release_timers.borrow_mut().remove(&released);
        }));
        self.0.release_timers.borrow_mut().insert(released, timer);
    }
}
