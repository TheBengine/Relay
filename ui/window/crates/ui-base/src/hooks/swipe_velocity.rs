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

pub fn push_velocity_sample(samples: &mut Vec<VelocitySample>, x: f64, y: f64) {
    samples.push(VelocitySample { x, y, timestamp: now() });
    if samples.len() > 10 {
        samples.drain(..samples.len() - 10);
    }
}

/// Pixels per millisecond over the last 100 ms.
pub fn calculate_swipe_velocity(samples: &[VelocitySample], now: f64) -> f64 {
    let first = samples.iter().position(|sample| now - sample.timestamp < 100.0);
    let (Some(first), Some(last)) = (first, samples.len().checked_sub(1)) else { return 0.0 };
    if last == first {
        return 0.0;
    }
    let (first, last) = (samples[first], samples[last]);
    let dt = last.timestamp - first.timestamp;
    if dt == 0.0 { 0.0 } else { (last.x - first.x).hypot(last.y - first.y) / dt }
}
