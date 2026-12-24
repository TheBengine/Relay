// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderMath.ts

/// `Math.min(max, Math.max(min, value))`: unlike `f64::clamp` it does not mind `min > max`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}
