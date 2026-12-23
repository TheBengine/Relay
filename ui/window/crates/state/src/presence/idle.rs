// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Idle.ts

use base::time::{now, MINUTE};
use rx::Obs;
use std::cell::Cell;

const IDLE_DURATION_MS: f64 = 10.0 * MINUTE;
const IDLE_CHECK_INTERVAL_MS: i32 = 30_000;

pub struct Idle {
    idle: Obs<bool>,
    afk: Obs<bool>,
    afk_threshold_ms: Cell<f64>,
    last_local_activity_time: Obs<f64>,
}
impl Default for Idle {
    fn default() -> Self {
        Self {
            idle: Obs::new(false),
            afk: Obs::new(false),
            afk_threshold_ms: Cell::new(IDLE_DURATION_MS),
            last_local_activity_time: Obs::new(now()),
        }
    }
}

rx::store!(pub fn idle() -> Idle = Idle::default(););

impl Idle {
    pub fn record_activity(&self) {
        rx::batch(|| {
            self.last_local_activity_time.set(now());
            self.apply_inactive_duration(0.0);
        });
    }
    pub fn is_idle(&self) -> bool {
        self.idle.get()
    }
    pub fn is_afk(&self) -> bool {
        self.afk.get()
    }
    pub fn set_afk_timeout_ms(&self, afk_threshold_ms: f64) {
        if self.afk_threshold_ms.replace(afk_threshold_ms) != afk_threshold_ms {
            self.update_idle_state();
        }
    }
    /// 0 while the user is there.
    pub fn get_idle_since(&self) -> f64 {
        if self.idle.get() {
            self.last_local_activity_time.get()
        } else {
            0.0
        }
    }
    pub fn get_inactive_duration_ms(&self, now: f64) -> f64 {
        (now - self.last_local_activity_time.get()).max(0.0)
    }
    fn update_idle_state(&self) {
        self.apply_inactive_duration(rx::untracked(|| self.get_inactive_duration_ms(now())));
    }
    fn apply_inactive_duration(&self, ms: f64) {
        rx::batch(|| {
            self.idle.set(ms >= IDLE_DURATION_MS);
            self.afk.set(ms >= self.afk_threshold_ms.get());
        });
    }
}

pub fn start() {
    std::mem::forget(host::timers::Timer::every(IDLE_CHECK_INTERVAL_MS, || idle().update_idle_state()));
}
