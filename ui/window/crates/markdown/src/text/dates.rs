// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/DateFormatter.ts and TimestampValidation.ts,
// packages/date_utils/src/DateTimestampStyle.ts

use crate::lookup::{lookup, Settings};
use base::constants::user_constants::{time_format_types, timestamp_format_types};
use base::time::{self, Preset, DAY, HOUR, MINUTE, SECOND};
pub use markdown_ast::TimestampStyle;

/// The last millisecond a date of JavaScript can stand for.
const LAST_DATE: f64 = 8.64e15;

/// The moment in milliseconds, unless the browser has no date for it.
pub fn date_from_unix_seconds(timestamp: u64) -> Option<f64> {
    let millis = timestamp as f64 * SECOND;
    (millis <= LAST_DATE).then_some(millis)
}

/// How the person wants dates written.
pub struct Writing {
    pub locale: String,
    pub hour12: bool,
    pub preset: Option<Preset>,
}

impl Writing {
    pub fn of(settings: &Settings) -> Self {
        let system = time::system_locale();
        let locale = time::regional_locale(settings.regional_format.as_deref(), &settings.locale, &system).to_owned();
        let hour12 = match settings.time_format {
            time_format_types::TWELVE_HOUR => true,
            time_format_types::TWENTY_FOUR_HOUR => false,
            _ => settings.timestamp_format != timestamp_format_types::ISO_8601 && time::uses_12_hours(&locale),
        };
        let preset = match settings.timestamp_format {
            timestamp_format_types::ISO_8601 => Some(Preset::Iso),
            timestamp_format_types::DAY_MONTH_YEAR => Some(Preset::DayMonthYear),
            timestamp_format_types::MONTH_DAY_YEAR => Some(Preset::MonthDayYear),
            _ => None,
        };
        Self { locale, hour12, preset }
    }
}

/// "3 days ago", rounded down in the largest unit that fits.
fn relative_time(at: f64, now: f64, locale: &str) -> String {
    let distance = (at - now).abs();
    let days = (distance / DAY).floor();
    let (number, unit) = match () {
        _ if days >= 365.0 => ((days / 365.0).floor(), "year"),
        _ if days >= 30.0 => ((days / 30.0).floor(), "month"),
        _ if days >= 7.0 => ((days / 7.0).floor(), "week"),
        _ if days > 0.0 => (days, "day"),
        _ if distance >= HOUR => ((distance / HOUR).floor(), "hour"),
        _ if distance >= MINUTE => ((distance / MINUTE).floor(), "minute"),
        _ => ((distance / SECOND).floor(), "second"),
    };
    let number = if at >= now { number } else { -number };
    time::relative(number, unit, locale, r#"{"numeric":"auto"}"#)
}

fn with_style(at: f64, style: TimestampStyle, writing: &Writing) -> String {
    use TimestampStyle::*;
    let Writing { locale, hour12, preset } = writing;
    if let Some(preset) = *preset {
        match style {
            ShortTime => return time::preset_time(at, preset, locale, *hour12, false),
            LongTime => return time::preset_time(at, preset, locale, *hour12, true),
            ShortDate => return time::preset_date(at, preset, locale),
            ShortDateShortTime => return time::preset_date_time(at, preset, locale, *hour12, false),
            ShortDateMediumTime => return time::preset_date_time(at, preset, locale, *hour12, true),
            _ => {}
        }
    }
    let clock = format!(r#""hour":"numeric","minute":"numeric","hour12":{hour12}"#);
    let options = match style {
        ShortTime => clock,
        LongTime => format!(r#"{clock},"second":"numeric""#),
        ShortDate => r#""year":"numeric","month":"numeric","day":"numeric""#.into(),
        LongDate => r#""month":"long","day":"numeric","year":"numeric""#.into(),
        ShortDateTime | RelativeTime => format!(r#""month":"long","day":"numeric","year":"numeric",{clock}"#),
        LongDateTime => format!(r#""weekday":"long","month":"long","day":"numeric","year":"numeric",{clock}"#),
        ShortDateShortTime => format!(r#""month":"numeric","day":"numeric","year":"numeric",{clock}"#),
        ShortDateMediumTime => {
            format!(r#""month":"numeric","day":"numeric","year":"numeric",{clock},"second":"numeric""#)
        }
    };
    time::date(at, locale, &format!("{{{options}}}"))
}

/// A timestamp as it stands in a message.
pub fn format_timestamp(timestamp: u64, style: TimestampStyle) -> String {
    let Some(at) = date_from_unix_seconds(timestamp).filter(|_| cfg!(target_arch = "wasm32")) else {
        return timestamp.to_string();
    };
    let settings = lookup().settings();
    if style == TimestampStyle::RelativeTime {
        return relative_time(at, time::now(), &settings.locale);
    }
    with_style(at, style, &Writing::of(&settings))
}

/// `getFormattedDateTimeWithSeconds`
pub fn date_time_with_seconds(at: f64) -> String {
    let Writing { locale, hour12, preset } = Writing::of(&lookup().settings());
    match preset {
        None => time::date_time_with_seconds(at, &locale, hour12),
        Some(preset) => time::preset_date_time(at, preset, &locale, hour12, true),
    }
}

/// Luxon's `DateTime.toRelative()`: whole units, years, months and days counted in the calendar.
pub fn relative_to_now(at: f64, locale: &str) -> String {
    let now = time::now();
    let (earlier, later) = if at < now { (at, now) } else { (now, at) };
    let distance = later - earlier;
    let (count, unit) = match () {
        _ if months_between(earlier, later) >= 12.0 => ((months_between(earlier, later) / 12.0).floor(), "year"),
        _ if months_between(earlier, later) >= 1.0 => (months_between(earlier, later), "month"),
        _ if days_between(earlier, later) >= 1.0 => (days_between(earlier, later), "day"),
        _ if distance >= HOUR => ((distance / HOUR).floor(), "hour"),
        _ if distance >= MINUTE => ((distance / MINUTE).floor(), "minute"),
        _ => ((distance / SECOND).floor(), "second"),
    };
    time::relative(if at < now { -count } else { count }, unit, locale, r#"{"numeric":"always","style":"long"}"#)
}

fn date(at: f64) -> js_sys::Date {
    js_sys::Date::new(&at.into())
}

/// The same clock time `months` later; the 31st becomes the last day of a shorter month.
fn plus_months(at: f64, months: f64) -> f64 {
    let moved = date(at);
    let day = moved.get_date();
    moved.set_date(1);
    moved.set_month((f64::from(moved.get_month()) + months) as u32);
    let first = moved.get_time();
    let last = date(first);
    last.set_month(last.get_month() + 1);
    last.set_date(0);
    moved.set_date(day.min(last.get_date()));
    moved.get_time()
}

fn months_between(earlier: f64, later: f64) -> f64 {
    let (a, b) = (date(earlier), date(later));
    let years = f64::from(b.get_full_year()) - f64::from(a.get_full_year());
    let mut months = years * 12.0 + f64::from(b.get_month()) - f64::from(a.get_month());
    while months > 0.0 && plus_months(earlier, months) > later {
        months -= 1.0;
    }
    months
}

fn days_between(earlier: f64, later: f64) -> f64 {
    let noon = |date: &js_sys::Date| {
        js_sys::Date::utc(f64::from(date.get_full_year()), f64::from(date.get_month())) + f64::from(date.get_date()) * DAY
    };
    let mut days = (noon(&date(later)) - noon(&date(earlier))) / DAY;
    while days > 0.0 {
        let moved = date(earlier);
        moved.set_date((f64::from(moved.get_date()) + days) as u32);
        if moved.get_time() <= later {
            break;
        }
        days -= 1.0;
    }
    days
}
