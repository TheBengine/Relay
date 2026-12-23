// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/DateFormatter.ts and TimestampValidation.ts,
// packages/date_utils/src/DateTimestampStyle.ts

use crate::lookup::{lookup, Settings};
use base::constants::user_constants::{time_format_types, timestamp_format_types};
use base::time::{self, Preset, DAY, HOUR, MINUTE, SECOND};
use markdown_ast::TimestampStyle;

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
