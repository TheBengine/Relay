// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderMath.ts

#[derive(Clone, PartialEq, Debug)]
pub struct MarkerState {
    pub min: f64,
    pub max: f64,
    /// Smallest first.
    pub sorted_markers: Vec<f64>,
    /// In percent, one for each marker.
    pub marker_positions: Vec<f64>,
}

/// As `Math.min(max, Math.max(min, value))`: does not panic when `min` is the larger.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    max.min(min.max(value))
}

fn closest_marker(value: f64, markers: &[f64]) -> f64 {
    let mut before: Option<f64> = None;
    for &marker in markers {
        if value <= marker {
            return match before {
                Some(before) if value != marker && marker - value >= value - before => before,
                _ => marker,
            };
        }
        before = Some(marker);
    }
    before.unwrap_or(value)
}

/// With `equidistant` the markers must differ, or two of them stand for one place.
pub fn build_marker_state(markers: &[f64], min_value: f64, max_value: f64, equidistant: bool) -> MarkerState {
    let mut sorted = markers.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (Some(&min), Some(&max)) = (sorted.first(), sorted.last()) else {
        return MarkerState { min: min_value, max: max_value, sorted_markers: sorted, marker_positions: Vec::new() };
    };
    let (last, range) = (sorted.len() - 1, max - min);
    let position = |(place, marker): (usize, &f64)| match (last, equidistant) {
        (0, _) => 0.0,
        (_, true) => place as f64 * (100.0 / last as f64),
        _ if range == 0.0 => 0.0,
        _ => 100.0 * (marker - min) / range,
    };
    let marker_positions = sorted.iter().enumerate().map(position).collect();
    MarkerState { min, max, sorted_markers: sorted, marker_positions }
}

/// Where a value stands, in percent, when all markers are equally far apart.
pub fn scale_value_equidistant(markers: &[f64], value: f64) -> f64 {
    let (Some(&first), Some(&last)) = (markers.first(), markers.last()) else { return 0.0 };
    if markers.len() < 2 {
        return 0.0;
    }
    let value = clamp(value, first, last);
    if value == last {
        return 100.0;
    }
    let segment = markers.windows(2).enumerate().find(|(_, pair)| value <= pair[1]);
    let Some((lower, pair)) = segment else { return 100.0 };
    100.0 * (lower as f64 + (value - pair[0]) / (pair[1] - pair[0])) / (markers.len() - 1) as f64
}

pub fn unscale_value_equidistant(markers: &[f64], percentage: f64) -> f64 {
    if markers.len() < 2 {
        return markers.first().copied().unwrap_or(0.0);
    }
    let position = clamp(percentage, 0.0, 100.0) / 100.0 * (markers.len() - 1) as f64;
    let lower = (position.floor() as usize).min(markers.len() - 2);
    markers[lower] + (markers[lower + 1] - markers[lower]) * (position - lower as f64)
}

pub fn snap_value_to_marker(value: f64, state: &MarkerState) -> f64 {
    closest_marker(value, &state.sorted_markers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers() {
        let state = build_marker_state(&[8.0, 0.0, 2.0], 5.0, 6.0, true);
        assert_eq!((state.min, state.max), (0.0, 8.0));
        assert_eq!(state.marker_positions, [0.0, 50.0, 100.0]);
        assert_eq!(build_marker_state(&[8.0, 0.0, 2.0], 5.0, 6.0, false).marker_positions, [0.0, 25.0, 100.0]);
        assert_eq!(build_marker_state(&[], 5.0, 6.0, false).min, 5.0);
        for (value, snapped) in [(-3.0, 0.0), (0.9, 0.0), (1.0, 0.0), (1.1, 2.0), (2.0, 2.0), (5.0, 2.0), (5.1, 8.0), (9.0, 8.0)] {
            assert_eq!(snap_value_to_marker(value, &state), snapped, "{value}");
        }
    }

    #[test]
    fn equidistant() {
        let markers = [0.0, 2.0, 8.0];
        for (value, percent) in [(0.0, 0.0), (1.0, 25.0), (2.0, 50.0), (5.0, 75.0), (8.0, 100.0)] {
            assert_eq!(scale_value_equidistant(&markers, value), percent);
            assert_eq!(unscale_value_equidistant(&markers, percent), value);
        }
        assert_eq!(scale_value_equidistant(&[4.0], 4.0), 0.0);
        assert_eq!(unscale_value_equidistant(&[4.0], 40.0), 4.0);
    }
}
