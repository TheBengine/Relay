// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/config/TimeWindowPresets.ts

use base::{tr, Str};

const EXPIRY_MATCH_TOLERANCE_MS: f64 = 60.0 * 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeWindowKey {
    /// For developers only.
    TenSeconds,
    FifteenMinutes,
    ThirtyMinutes,
    OneHour,
    ThreeHours,
    FourHours,
    EightHours,
    TwentyFourHours,
    ThreeDays,
    Never,
}
use TimeWindowKey::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeWindowPreset {
    pub key: TimeWindowKey,
    /// `None` is for ever.
    pub minutes: Option<f64>,
}

pub const DEFAULT_TIME_WINDOW_KEY: TimeWindowKey = TwentyFourHours;
const BASE: [TimeWindowKey; 8] =
    [FifteenMinutes, ThirtyMinutes, OneHour, ThreeHours, FourHours, EightHours, TwentyFourHours, ThreeDays];

impl TimeWindowKey {
    pub fn as_str(self) -> &'static str {
        match self {
            TenSeconds => "10s",
            FifteenMinutes => "15m",
            ThirtyMinutes => "30m",
            OneHour => "1h",
            ThreeHours => "3h",
            FourHours => "4h",
            EightHours => "8h",
            TwentyFourHours => "24h",
            ThreeDays => "3d",
            Never => "never",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        BASE.into_iter().chain([TenSeconds, Never]).find(|key| key.as_str() == text)
    }

    pub fn minutes(self) -> Option<f64> {
        Some(match self {
            TenSeconds => 10.0 / 60.0,
            FifteenMinutes => 15.0,
            ThirtyMinutes => 30.0,
            OneHour => 60.0,
            ThreeHours => 180.0,
            FourHours => 240.0,
            EightHours => 480.0,
            TwentyFourHours => 1440.0,
            ThreeDays => 4320.0,
            Never => return None,
        })
    }

    fn preset(self) -> TimeWindowPreset {
        TimeWindowPreset { key: self, minutes: self.minutes() }
    }
}

/// `TIME_WINDOW_LABEL_MESSAGES`
pub fn time_window_label(key: TimeWindowKey) -> Str {
    match key {
        TenSeconds => tr!("10 seconds"),
        FifteenMinutes => tr!("15 minutes"),
        ThirtyMinutes => tr!("30 minutes"),
        OneHour => tr!("1 hour"),
        ThreeHours => tr!("3 hours"),
        FourHours => tr!("4 hours"),
        EightHours => tr!("8 hours"),
        TwentyFourHours => tr!("24 hours"),
        ThreeDays => tr!("3 days"),
        Never => tr!("Don't clear"),
    }
}

/// `TIME_WINDOW_FOR_LABEL_MESSAGES`; for ever has none.
pub fn time_window_for_label(key: TimeWindowKey) -> Option<Str> {
    (key != Never).then(|| format!("For {}", time_window_label(key)).into())
}

pub fn minutes_to_ms(minutes: Option<f64>) -> Option<f64> {
    minutes.map(|minutes| minutes * 60.0 * 1000.0)
}

/// For ever stands first. The source's defaults: no developer options, with `include_never`.
pub fn get_time_window_presets(include_developer_options: bool, include_never: bool) -> Vec<TimeWindowPreset> {
    let never = include_never.then_some(Never);
    let developer = include_developer_options.then_some(TenSeconds);
    never.into_iter().chain(developer).chain(BASE).map(TimeWindowKey::preset).collect()
}

pub fn get_finite_time_window_presets(include_developer_options: bool) -> Vec<TimeWindowPreset> {
    get_time_window_presets(include_developer_options, false)
}

/// The choice that fits what is left of the time. The source's defaults: no developer options, `DEFAULT_TIME_WINDOW_KEY`.
pub fn get_time_window_key_for_expires_at(
    expires_at: Option<f64>,
    include_developer_options: bool,
    reference_time: f64,
    fallback_key: TimeWindowKey,
) -> TimeWindowKey {
    let Some(expires_at) = expires_at else { return Never };
    let remaining = expires_at - reference_time;
    if !remaining.is_finite() || remaining <= 0.0 {
        return fallback_key;
    }
    let presets = get_finite_time_window_presets(include_developer_options);
    let fits = |preset: &&TimeWindowPreset| {
        minutes_to_ms(preset.minutes).is_some_and(|ms| remaining <= ms + EXPIRY_MATCH_TOLERANCE_MS)
    };
    presets.iter().find(fits).or(presets.last()).map_or(fallback_key, |preset| preset.key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_choice() {
        let key = |minutes: f64| get_time_window_key_for_expires_at(Some(minutes * 60_000.0), false, 0.0, DEFAULT_TIME_WINDOW_KEY);
        assert_eq!(key(16.0), FifteenMinutes);
        assert_eq!(key(16.1), ThirtyMinutes);
        assert_eq!(key(99_999.0), ThreeDays);
        assert_eq!(key(-1.0), TwentyFourHours);
        assert_eq!(get_time_window_key_for_expires_at(None, false, 0.0, OneHour), Never);
        let keys: Vec<_> = get_time_window_presets(true, true).iter().map(|preset| preset.key.as_str()).collect();
        assert_eq!(keys, ["never", "10s", "15m", "30m", "1h", "3h", "4h", "8h", "24h", "3d"]);
        assert_eq!(time_window_for_label(OneHour).as_deref(), Some("For 1 hour"));
    }
}
