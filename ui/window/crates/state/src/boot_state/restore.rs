// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootStateRestore.ts

use crate::initialization;
use host::timers::Timer;
use rx::Obs;
use std::cell::RefCell;

const STALE_RECONNECT_NOTICE_GRACE_MS: f64 = 10_000.0;

/// For a while nobody is told that the window shown is the last one.
#[derive(Default)]
pub struct BootStateRestore {
    stale_grace_active: Obs<bool>,
    was_restored: Obs<bool>,
    grace: RefCell<Option<Timer>>,
}

rx::store!(pub fn boot_state_restore() -> BootStateRestore = BootStateRestore::default(););

impl BootStateRestore {
    pub fn stale_grace_active(&self) -> bool {
        self.stale_grace_active.get()
    }
    /// Whether this visit began with the last one.
    pub fn was_restored(&self) -> bool {
        self.was_restored.get()
    }

    pub(super) fn enter_stale(&'static self) -> bool {
        if !initialization().set_stale() {
            return false;
        }
        self.was_restored.set(true);
        self.stale_grace_active.set(true);
        self.grace.replace(Some(Timer::after(STALE_RECONNECT_NOTICE_GRACE_MS, || self.stale_grace_active.set(false))));
        true
    }
}

pub(super) fn start() {
    rx::reaction(
        || initialization().is_stale(),
        |stale, _| {
            if !stale {
                boot_state_restore().grace.take();
                boot_state_restore().stale_grace_active.set(false);
            }
        },
    )
    .forever();
}
