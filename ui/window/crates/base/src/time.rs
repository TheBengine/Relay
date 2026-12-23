// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/date_utils/src

//! Moments, as milliseconds since 1970 (`f64`, as `Date.getTime()`), and how they are written.
//!
//! The person may choose the formats of any country, so writing is left to
//! the browser's `Intl`; only [`parse`] and [`now`] work without a browser.

use wasm_bindgen::prelude::wasm_bindgen;

pub const SECOND: f64 = 1000.0;
pub const MINUTE: f64 = 60.0 * SECOND;
pub const HOUR: f64 = 60.0 * MINUTE;
pub const DAY: f64 = 24.0 * HOUR;

/// `Date.now()`
pub fn now() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now();
    #[cfg(not(target_arch = "wasm32"))]
    std::time::UNIX_EPOCH.elapsed().map_or(0.0, |since| since.as_millis() as f64)
}

/// Reads the times a server writes: `2026-12-01T10:00:00.000Z`, also with an
/// offset, without a fraction, or only a day.
pub fn parse(text: &str) -> Option<f64> {
    let (day, rest) = text.split_at_checked(10)?;
    let mut parts = day.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if rest.is_empty() {
        return Some(days as f64 * DAY);
    }
    let rest = rest.strip_prefix(['T', 't', ' '])?;
    let zone_at = rest.find(['Z', 'z', '+', '-'])?;
    let (clock, zone) = rest.split_at(zone_at);
    let minutes = |text: &str| {
        let (hours, minutes) = text.split_once(':').or_else(|| text.split_at_checked(2))?;
        Some(hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?)
    };
    let offset = match zone.split_at(1) {
        ("+", zone) => minutes(zone)?,
        ("-", zone) => -minutes(zone)?,
        (_, "") => 0,
        _ => return None,
    };
    let (hours_and_minutes, seconds) = clock.split_at_checked(5)?;
    let seconds: f64 = match seconds.strip_prefix(':') {
        Some(seconds) => seconds.parse().ok()?,
        None if seconds.is_empty() => 0.0,
        None => return None,
    };
    let ms = (minutes(hours_and_minutes)? - offset) as f64 * MINUTE + (seconds * 1000.0 + 1e-6).floor();
    Some(days as f64 * DAY + ms)
}

/// Days since 1970 of a day in the Gregorian calendar (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// `Date.toISOString()`
pub fn iso(at: f64) -> String {
    let days = (at / DAY).floor();
    let ms = (at - days * DAY) as i64;
    let z = days as i64 + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let m = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let (hour, minute, second, ms) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{ms:03}Z")
}

#[wasm_bindgen(inline_js = r#"
const made = new Map();
// A formatter of Intl, made once; a locale the browser does not know counts as en-US.
function get(kind, locale, options) {
	const key = kind + locale + options; let it = made.get(key);
	if (!it) {
		let known = false; try { known = locale !== '' && Intl.DateTimeFormat.supportedLocalesOf(locale).length > 0; } catch {}
		made.set(key, it = new Intl[kind](known ? locale : 'en-US', JSON.parse(options)));
	}
	return it;
}
export function intl_date(locale, options, at) { return get('DateTimeFormat', locale, options).format(at); }
export function intl_part(locale, options, at, type) { return get('DateTimeFormat', locale, options).formatToParts(at).find(p => p.type === type)?.value ?? ''; }
export function intl_12_hours(locale) { return get('DateTimeFormat', locale, '{"hour":"numeric"}').resolvedOptions().hour12 === true; }
export function intl_number(locale, options, n) { return get('NumberFormat', locale, options).format(n); }
export function intl_relative(locale, options, n, unit) { return get('RelativeTimeFormat', locale, options).format(n, unit); }
export function intl_list(locale, options, items) { return get('ListFormat', locale, options).format(items); }
export function intl_compare(locale, options, a, b) { return get('Collator', locale, options).compare(a, b); }
export function own_locale() { return navigator.language || 'en-US'; }
"#)]
extern "C" {
    fn intl_date(locale: &str, options: &str, at: f64) -> String;
    fn intl_part(locale: &str, options: &str, at: f64, part: &str) -> String;
    fn intl_12_hours(locale: &str) -> bool;
    fn intl_number(locale: &str, options: &str, number: f64) -> String;
    fn intl_relative(locale: &str, options: &str, number: f64, unit: &str) -> String;
    fn intl_list(locale: &str, options: &str, items: Vec<String>) -> String;
    fn intl_compare(locale: &str, options: &str, a: &str, b: &str) -> i32;
    fn own_locale() -> String;
}

/// `new Intl.DateTimeFormat(locale, options).format(at)`; the options are written as JSON.
pub fn date(at: f64, locale: &str, options: &str) -> String {
    intl_date(locale, options, at)
}

/// `new Intl.NumberFormat(locale, options).format(number)`, for numbers in the person's own format.
/// In English texts [`crate::numbers::number`] does.
pub fn local_number(number: f64, locale: &str, options: &str) -> String {
    intl_number(locale, options, number)
}

/// `new Intl.RelativeTimeFormat(locale, options).format(number, unit)`: "2 hours ago"
pub fn relative(number: f64, unit: &str, locale: &str, options: &str) -> String {
    intl_relative(locale, options, number, unit)
}

/// `new Intl.ListFormat(locale, options).format(items)`: "a, b and c"
pub fn list(items: Vec<String>, locale: &str, options: &str) -> String {
    intl_list(locale, options, items)
}

/// `new Intl.Collator(locale, options).compare(a, b)`; `a.localeCompare(b)` is `compare(a, b, "", "{}")`.
pub fn compare(a: &str, b: &str, locale: &str, options: &str) -> std::cmp::Ordering {
    intl_compare(locale, options, a, b).cmp(&0)
}

/// Whether this locale writes 1 PM and not 13.
pub fn uses_12_hours(locale: &str) -> bool {
    intl_12_hours(locale)
}

/// The language of the browser, `navigator.language`.
pub fn system_locale() -> String {
    own_locale()
}

/// `resolveRegionalFormatLocale`: in which country's way dates are written.
pub fn regional_locale<'a>(regional_format: Option<&'a str>, language: &'a str, system: &'a str) -> &'a str {
    match regional_format {
        None => language,
        Some("system") => system,
        Some(format) => format,
    }
}

fn clock(hour12: bool, seconds: bool) -> String {
    let seconds = if seconds { r#","second":"2-digit""# } else { "" };
    format!(r#"{{"hour":"numeric","minute":"2-digit"{seconds},"hour12":{hour12}}}"#)
}

/// 14/11/2026, 21:03
pub fn date_time(at: f64, locale: &str, hour12: bool) -> String {
    let options = r#"{"month":"numeric","day":"numeric","year":"numeric","hour":"numeric","minute":"2-digit","hour12":"#;
    date(at, locale, &format!("{options}{hour12}}}"))
}

/// 14 Nov 2026
pub fn short_date(at: f64, locale: &str) -> String {
    date(at, locale, r#"{"month":"short","day":"numeric","year":"numeric"}"#)
}

/// 14 November 2026
pub fn long_date(at: f64, locale: &str) -> String {
    date(at, locale, r#"{"month":"long","day":"numeric","year":"numeric"}"#)
}

/// Saturday, 14 November 2026
pub fn full_date(at: f64, locale: &str) -> String {
    date(at, locale, r#"{"weekday":"long","month":"long","day":"numeric","year":"numeric"}"#)
}

/// 21:03
pub fn clock_time(at: f64, locale: &str, hour12: bool) -> String {
    date(at, locale, &clock(hour12, false))
}

/// 14/11/26, 21:03
pub fn compact_date_time(at: f64, locale: &str, hour12: bool) -> String {
    let day = date(at, locale, r#"{"month":"numeric","day":"numeric","year":"2-digit"}"#);
    format!("{day}, {}", clock_time(at, locale, hour12))
}

/// Saturday, 14 November 2026 21:03:09
pub fn date_time_with_seconds(at: f64, locale: &str, hour12: bool) -> String {
    format!("{} {}", full_date(at, locale), date(at, locale, &clock(hour12, true)))
}

/// Today at 21:03, Yesterday at 21:03, or the date and time.
pub fn relative_date(at: f64, locale: &str, hour12: bool, now: f64) -> String {
    match days_between(now, at) {
        0 => format!("Today at {}", clock_time(at, locale, hour12)),
        1 => format!("Yesterday at {}", clock_time(at, locale, hour12)),
        _ => date_time(at, locale, hour12),
    }
}

/// The formats a person can fix in the settings (`TimestampFormatTypes` without `AUTO`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Iso,
    DayMonthYear,
    MonthDayYear,
}

pub fn preset_date(at: f64, preset: Preset, locale: &str) -> String {
    if preset == Preset::Iso {
        let (year, month, day) = local_day(at);
        return format!("{year}-{month:02}-{day:02}");
    }
    let options = r#"{"day":"2-digit","month":"2-digit","year":"numeric"}"#;
    let [day, month, year] = ["day", "month", "year"].map(|part| intl_part(locale, options, at, part));
    if preset == Preset::DayMonthYear {
        format!("{day}/{month}/{year}")
    } else {
        format!("{month}/{day}/{year}")
    }
}

pub fn preset_time(at: f64, preset: Preset, locale: &str, hour12: bool, seconds: bool) -> String {
    let options = clock(hour12, seconds);
    if preset != Preset::Iso {
        return date(at, locale, &options);
    }
    let options = options.replace(r#""hour":"numeric""#, r#""hour":"2-digit","numberingSystem":"latn""#);
    date(at, locale, &options)
}

pub fn preset_date_time(at: f64, preset: Preset, locale: &str, hour12: bool, seconds: bool) -> String {
    format!("{} {}", preset_date(at, preset, locale), preset_time(at, preset, locale, hour12, seconds))
}

/// Year, month (from 1) and day where the person is.
pub fn local_day(at: f64) -> (i32, u32, u32) {
    let day = js_sys::Date::new(&at.into());
    (day.get_full_year() as i32, day.get_month() + 1, day.get_date())
}

pub fn is_same_day(a: f64, b: f64) -> bool {
    local_day(a) == local_day(b)
}

/// How many midnights lie between them where the person is; positive when `a` is later.
pub fn days_between(a: f64, b: f64) -> i64 {
    let days = |at| {
        let (year, month, day) = local_day(at);
        days_from_civil(year.into(), month.into(), day.into())
    };
    days(a) - days(b)
}

/// 1:02:03 or 2:03
pub fn duration(seconds: f64) -> String {
    let all = if seconds.is_finite() && seconds >= 0.0 { seconds as u64 } else { 0 };
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Now,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

/// How long ago (or until), in the largest unit that fits. `least_minute`: never `Now`, but 1 minute.
pub fn short_relative(at: f64, now: f64, least_minute: bool) -> (Unit, u64) {
    let minutes = ((at - now).abs() / MINUTE) as u64;
    let (hours, days) = (minutes / 60, minutes / 60 / 24);
    match () {
        _ if minutes == 0 && least_minute => (Unit::Minute, 1),
        _ if minutes == 0 => (Unit::Now, 0),
        _ if minutes < 60 => (Unit::Minute, minutes),
        _ if hours < 24 => (Unit::Hour, hours),
        _ if days < 7 => (Unit::Day, days),
        _ if days < 30 => (Unit::Week, days / 7),
        _ if days < 365 => (Unit::Month, days / 30),
        _ => (Unit::Year, days / 365),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_iso() {
        for (text, ms) in [("1970-01-01T00:00:00.000Z", 0.0), ("2026-12-23T06:50:05.123Z", 1_798_008_605_123.0), ("1969-12-31T23:59:59.999Z", -1.0), ("2024-02-29T12:00:00.000Z", 1_709_208_000_000.0)] {
            assert_eq!(parse(text), Some(ms), "{text}");
            assert_eq!(iso(ms), text);
        }
        assert_eq!(parse("2026-12-23T07:50:05.123456+01:00"), Some(1_798_008_605_123.0));
        assert_eq!(parse("2026-12-23T06:50:05Z"), Some(1_798_008_605_000.0));
        assert_eq!(parse("2024-02-29"), Some(1_709_164_800_000.0));
        for text in ["", "today", "2026-13-01", "2026-12-23T06", "2026-12-23Tab:cd:efZ"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn durations() {
        assert_eq!([0.0, 9.9, 61.0, 3723.0, f64::NAN, -1.0].map(duration), ["0:00", "0:09", "1:01", "1:02:03", "0:00", "0:00"]);
        let ago = |ms| short_relative(0.0, ms, false);
        assert_eq!(ago(59_000.0), (Unit::Now, 0));
        assert_eq!([ago(61_000.0), ago(HOUR), ago(6.0 * DAY)], [(Unit::Minute, 1), (Unit::Hour, 1), (Unit::Day, 6)]);
        assert_eq!([ago(29.0 * DAY), ago(364.0 * DAY), ago(800.0 * DAY)], [(Unit::Week, 4), (Unit::Month, 12), (Unit::Year, 2)]);
        assert_eq!(short_relative(5.0, 0.0, true), (Unit::Minute, 1));
    }
}
