// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/PercentageFormatting.ts

use base::time::local_number;

/// Halves go up, as with `Math.round`.
pub fn round_percentage(value: f64) -> f64 {
    if value.is_finite() { (value + 0.5).floor() } else { 0.0 }
}

pub fn format_rounded_percentage(locale: &str, value: f64) -> String {
    local_number(round_percentage(value) / 100.0, locale, r#"{"style":"percent","maximumFractionDigits":0}"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds() {
        assert_eq!([2.5, -2.5, 0.4, f64::NAN, f64::INFINITY].map(round_percentage), [3.0, -2.0, 0.0, 0.0, 0.0]);
    }
}
