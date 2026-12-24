// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/SwipeVelocity.ts


pub const SWIPE_VELOCITY_THRESHOLD: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelocitySample {
    pub x: f64,
    pub y: f64,
    pub timestamp: f64,
}

