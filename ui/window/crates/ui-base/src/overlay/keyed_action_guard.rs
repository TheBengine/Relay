// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/overlay/KeyedActionGuard.ts

use crate::utils::later;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

const RELEASE_DELAY_MS: i32 = 2000;

/// Lets an action for one thing (a button of a list) run only once at a time.
#[derive(Clone, Default)]
pub struct KeyedActionGuard(Rc<RefCell<Vec<(Str, Option<Timer>)>>>);

impl KeyedActionGuard {
    pub fn new() -> Self {
        Self::default()
    }
    /// False while the one before is still running.
    pub fn begin(&self, key: &Str) -> bool {
        let mut running = self.0.borrow_mut();
        let is_free = !running.iter().any(|(known, _)| known == key);
        if is_free {
            running.push((key.clone(), None));
        }
        is_free
    }
    pub fn release(&self, key: &Str) {
        let mut running = self.0.borrow_mut();
        if let Some(at) = running.iter().position(|(known, _)| known == key) {
            later(running.swap_remove(at));
        }
    }
    /// Releases it in two seconds.
    pub fn schedule_release(&self, key: &Str) {
        let (this, released) = (self.clone(), key.clone());
        let timer = Timer::after(RELEASE_DELAY_MS, move || this.release(&released));
        if let Some((_, old)) = self.0.borrow_mut().iter_mut().find(|(known, _)| known == key) {
            *old = Some(timer);
        }
    }
}
