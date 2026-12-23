// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/date_utils/src

//! Moments, as milliseconds since 1970 (`f64`, as `Date.getTime()`), and how they are written.
//!
//! The person may choose the formats of any country, so writing is left to
//! the browser's `Intl`. The server's own form is read and written by [`crate::wire::When`].

use std::cell::RefCell;
use std::collections::HashMap;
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
const hours = new Map();
export function intl_12_hours(locale) {
	let is_12 = hours.get(locale);
	if (is_12 === undefined) hours.set(locale, is_12 = get('DateTimeFormat', locale, '{"hour":"numeric"}').resolvedOptions().hour12 === true);
	return is_12;
}
export function intl_number(locale, options, n) { return get('NumberFormat', locale, options).format(n); }
export function intl_relative(locale, options, n, unit) { return get('RelativeTimeFormat', locale, options).format(n, unit); }
export function intl_list(locale, options, items) { return get('ListFormat', locale, options).format(items); }
export function intl_compare(locale, options, a, b) { return get('Collator', locale, options).compare(a, b); }
export function intl_language(locale, code) { try { return get('DisplayNames', locale, '{"type":"language"}').of(code) ?? code; } catch { return code; } }
export function own_locale() { return navigator.language || 'en-US'; }
"#)]
extern "C" {
    fn intl_date(locale: &str, options: &str, at: f64) -> String;
    fn intl_part(locale: &str, options: &str, at: f64, part: &str) -> String;
    fn intl_12_hours(locale: &str) -> bool;
    fn intl_language(locale: &str, code: &str) -> String;
    fn intl_number(locale: &str, options: &str, number: f64) -> String;
    fn intl_relative(locale: &str, options: &str, number: f64, unit: &str) -> String;
    fn intl_list(locale: &str, options: &str, items: Vec<String>) -> String;
    fn intl_compare(locale: &str, options: &str, a: &str, b: &str) -> i32;
    fn own_locale() -> String;
}

/// `new Intl.DateTimeFormat(locale, options).format(at)`; the options are written as JSON.
/// The last ones are kept: a list of messages asks for the same dates each time it is shown.
pub fn date(at: f64, locale: &str, options: &str) -> String {
    const MOST: usize = 4000;
    thread_local!(static WRITTEN: RefCell<HashMap<String, String>> = RefCell::default());
    let key = format!("{}|{locale}|{options}", at.to_bits());
    WRITTEN.with_borrow_mut(|written| {
        if written.len() >= MOST {
            written.clear();
        }
        written.entry(key).or_insert_with(|| intl_date(locale, options, at)).clone()
    })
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

/// `new Intl.DisplayNames([locale], {type: 'language'}).of(code)`: "Danish (Denmark)"
pub fn language_name(code: &str, locale: &str) -> String {
    intl_language(locale, code)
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
        crate::wire::days(year.into(), month.into(), day.into())
    };
    days(a) - days(b)
}

/// Days from 1 January 1970 to a day (month from 1).
pub fn utc_days(year: i32, month: i32, day: i32) -> i64 {
    crate::wire::days(year.into(), month.into(), day.into())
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

#[wasm_bindgen(inline_js = r#"
export function zone_offset(zone) {
	try {
		const now = new Date(), at = {};
		const parts = new Intl.DateTimeFormat('en-US', {timeZone: zone, year: 'numeric', month: '2-digit', day: '2-digit',
			hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23'}).formatToParts(now);
		for (const part of parts) at[part.type] = Number(part.value);
		return Math.round((Date.UTC(at.year, at.month - 1, at.day, at.hour, at.minute, at.second) - now.getTime()) / 60000);
	} catch { return NaN; }
}
"#)]
extern "C" {
    fn zone_offset(zone: &str) -> f64;
}

/// `getCurrentTimeZoneOffsetMinutes`: how many minutes a zone like `Europe/Copenhagen` is ahead of UTC now.
pub fn time_zone_offset(zone: &str) -> Option<i32> {
    let zone = zone.trim();
    let minutes = if zone.is_empty() { f64::NAN } else { zone_offset(zone) };
    minutes.is_finite().then_some(minutes as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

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
