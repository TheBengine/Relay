// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderMath.ts

/// `Math.min(max, Math.max(min, value))`: unlike `f64::clamp` it does not mind `min > max`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerState {
    pub min: f64,
    pub max: f64,
    pub range: f64,
    pub sorted_markers: Vec<f64>,
    pub marker_positions: Vec<f64>,
    pub closest_marker_index: Option<usize>,
}

fn find_closest_marker_index(value: f64, markers: &[f64]) -> usize {
    let mut previous_diff = 0.0;
    for (i, &marker) in markers.iter().enumerate() {
        if value == marker {
            return i;
        }
        if value < marker {
            if previous_diff == 0.0 || marker - value < previous_diff {
                return i;
            }
            return i - 1;
        }
        previous_diff = value - marker;
    }
    markers.len().saturating_sub(1)
}

/// Where the source throws for equidistant markers that are not finite and
/// rising, this complains in the console and goes on.
pub fn build_marker_state(
    markers: Option<&[f64]>,
    min_value: f64,
    max_value: f64,
    value: f64,
    equidistant: bool,
) -> MarkerState {
    let mut sorted: Vec<f64> = markers.unwrap_or_default().to_vec();
    sorted.sort_by(f64::total_cmp);
    let (Some(&min), Some(&max)) = (sorted.first(), sorted.last()) else {
        return MarkerState { min: min_value, max: max_value, range: max_value - min_value, ..Default::default() };
    };
    if equidistant && (sorted.iter().any(|m| !m.is_finite()) || sorted.windows(2).any(|pair| pair[1] <= pair[0])) {
        complain("Equidistant slider markers must be finite and strictly increasing.");
    }
    let closest_marker_index = Some(find_closest_marker_index(value, &sorted));
    let range = max - min;
    let marker_positions = if sorted.len() == 1 {
        vec![0.0]
    } else if equidistant {
        (0..sorted.len()).map(|i| i as f64 * (100.0 / (sorted.len() - 1) as f64)).collect()
    } else {
        sorted.iter().map(|marker| if range == 0.0 { 0.0 } else { 100.0 * (marker - min) / range }).collect()
    };
    MarkerState { min, max, range, sorted_markers: sorted, marker_positions, closest_marker_index }
}

pub fn scale_value_equidistant(markers: &[f64], value: f64) -> f64 {
    let (Some(&first), Some(&last), true) = (markers.first(), markers.last(), markers.len() >= 2) else { return 0.0 };
    let bounded = clamp(value, first, last);
    if bounded == last {
        return 100.0;
    }
    let upper = (1..markers.len() - 1).find(|&i| bounded <= markers[i]).unwrap_or(markers.len() - 1);
    let lower = upper - 1;
    let segment_range = markers[upper] - markers[lower];
    if segment_range <= 0.0 {
        complain("Equidistant slider markers must be strictly increasing.");
        return 0.0;
    }
    let progress = (bounded - markers[lower]) / segment_range;
    100.0 * (lower as f64 + progress) / (markers.len() - 1) as f64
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
    let markers = &state.sorted_markers;
    markers.get(find_closest_marker_index(value, markers)).copied().unwrap_or(value)
}

fn complain(text: &str) {
    view::web::console::error_1(&text.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_snap_to_the_nearest_marker() {
        let state = build_marker_state(Some(&[10.0, 0.0, 4.0]), 0.0, 1.0, 6.0, false);
        assert_eq!(state.marker_positions, [0.0, 40.0, 100.0]);
        assert_eq!(state.closest_marker_index, Some(1));
        assert_eq!([-5.0, 2.0, 7.0, 8.0, 99.0].map(|v| snap_value_to_marker(v, &state)), [0.0, 0.0, 4.0, 10.0, 10.0]);
        assert_eq!(snap_value_to_marker(3.0, &build_marker_state(None, 0.0, 1.0, 0.0, false)), 3.0);
    }

    #[test]
    fn equidistant_markers_scale_there_and_back() {
        let markers = [0.0, 10.0, 100.0];
        assert_eq!([0.0, 5.0, 10.0, 55.0, 100.0, 200.0].map(|v| scale_value_equidistant(&markers, v)), [0.0, 25.0, 50.0, 75.0, 100.0, 100.0]);
        assert_eq!([0.0, 25.0, 75.0, 100.0].map(|v| unscale_value_equidistant(&markers, v)), [0.0, 5.0, 55.0, 100.0]);
    }
}
