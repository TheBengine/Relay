// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/DateFormatting.ts

//! Moments as this person wants to read them. Every function takes milliseconds since 1970.

use crate::user::locale_utils::get_formatting_locale;
use crate::user_settings;
use base::constants::user_constants::{time_format_types, timestamp_format_types};
use base::time::{self, Preset};
use base::{tr, Str};

pub fn resolve_hour12(locale: &str, time_format: u32, timestamp_format: u32) -> bool {
    match time_format {
        time_format_types::TWELVE_HOUR => true,
        time_format_types::TWENTY_FOUR_HOUR => false,
        _ => timestamp_format != timestamp_format_types::ISO_8601 && time::uses_12_hours(locale),
    }
}

pub fn should_use_12_hour_format(locale: &str) -> bool {
    resolve_hour12(locale, user_settings().time_format(), user_settings().timestamp_format())
}

pub fn to_date_format_preset(timestamp_format: u32) -> Option<Preset> {
    match timestamp_format {
        timestamp_format_types::ISO_8601 => Some(Preset::Iso),
        timestamp_format_types::DAY_MONTH_YEAR => Some(Preset::DayMonthYear),
        timestamp_format_types::MONTH_DAY_YEAR => Some(Preset::MonthDayYear),
        _ => None,
    }
}

pub fn get_date_format_preset() -> Option<Preset> {
    to_date_format_preset(user_settings().timestamp_format())
}

fn format_time(at: f64, locale: &str, hour12: bool) -> Str {
    match get_date_format_preset() {
        None => time::clock_time(at, locale, hour12).into(),
        Some(preset) => time::preset_time(at, preset, locale, hour12, false).into(),
    }
}

/// Day and time, by `plain` where the person has not fixed a form.
fn date_time(at: f64, seconds: bool, plain: fn(f64, &str, bool) -> String) -> Str {
    let locale = get_formatting_locale();
    let hour12 = should_use_12_hour_format(&locale);
    match get_date_format_preset() {
        None => plain(at, &locale, hour12).into(),
        Some(preset) => time::preset_date_time(at, preset, &locale, hour12, seconds).into(),
    }
}

/// Today at 21:03, Yesterday at 21:03, or the date and time.
pub fn get_relative_date_string(at: f64) -> Str {
    let days = time::days_between(time::now(), at);
    if !matches!(days, 0 | 1) {
        return get_formatted_date_time(at);
    }
    let time_string = get_formatted_time(at);
    if days == 0 {
        tr!("Today at {timeString}", timeString = time_string)
    } else {
        tr!("Yesterday at {timeString}", timeString = time_string)
    }
}

pub fn get_formatted_date_time(at: f64) -> Str {
    date_time(at, false, time::date_time)
}

pub fn get_formatted_short_date(at: f64) -> Str {
    let locale = get_formatting_locale();
    match get_date_format_preset() {
        None => time::short_date(at, &locale).into(),
        Some(preset) => time::preset_date(at, preset, &locale).into(),
    }
}

pub fn get_formatted_time(at: f64) -> Str {
    let locale = get_formatting_locale();
    format_time(at, &locale, should_use_12_hour_format(&locale))
}

pub fn get_formatted_compact_date_time(at: f64) -> Str {
    date_time(at, false, time::compact_date_time)
}

pub fn get_formatted_full_date(at: f64) -> Str {
    time::full_date(at, &get_formatting_locale()).into()
}

pub fn get_formatted_date_time_with_seconds(at: f64) -> Str {
    date_time(at, true, time::date_time_with_seconds)
}
