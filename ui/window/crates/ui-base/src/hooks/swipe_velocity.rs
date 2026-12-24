// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/SwipeVelocity.ts

use view::prelude::*;

pub const SWIPE_VELOCITY_THRESHOLD: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelocitySample {
    pub x: f64,
    pub y: f64,
    pub timestamp: f64,
}

/// `performance.now()`.
pub fn now() -> f64 {
    dom::window().performance().map_or(0.0, |performance| performance.now())
}

