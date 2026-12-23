// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/SearchQueryParser.ts: the dates of `before:`, `after:` and `during:`

use calendar::{date, day_of, first_weekday, parse_freely, weekday};
use state::search::search_text_matching::fuzzy_search;

const YEAR_FLOOR: i32 = 2015;

const WEEKDAY_NAMES: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MONTH_NAMES: [&str; 12] = [
    "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
];
const RELATIVE_DATE_WORDS: [&str; 5] = ["today", "yesterday", "week", "month", "year"];

/// A year, a month from 1 and a day from 1; a month or day outside its range counts on into the next.
type Day = (i32, i32, i32);

/// Where the person is, in milliseconds since 1970.
#[cfg(target_arch = "wasm32")]
mod calendar {
    use super::Day;
    use js_sys::Date;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(inline_js = r#"
export function first_weekday(locale) {
	try {
		const one = new Intl.Locale(locale);
		return (one.getWeekInfo ? one.getWeekInfo() : one.weekInfo).firstDay || 1;
	} catch { return 1; }
}
"#)]
    extern "C" {
        #[wasm_bindgen(js_name = first_weekday)]
        fn js_first_weekday(locale: &str) -> i32;
    }

    pub fn date((year, month, day): Day, hour: i32, minute: i32, second: i32, ms: i32) -> f64 {
        Date::new_with_year_month_day_hr_min_sec_milli(year as u32, month - 1, day, hour, minute, second, ms).get_time()
    }
    pub fn day_of(at: f64) -> Day {
        let (year, month, day) = base::time::local_day(at);
        (year, month as i32, day as i32)
    }
    /// 1 is Monday.
    pub fn weekday(at: f64) -> i32 {
        (Date::new(&at.into()).get_day() as i32 + 6) % 7 + 1
    }
    pub fn first_weekday() -> i32 {
        js_first_weekday(&base::time::system_locale())
    }
    /// `new Date(text)`
    pub fn parse_freely(text: &str) -> Option<f64> {
        Some(Date::new(&text.into()).get_time()).filter(|at| at.is_finite())
    }
}

/// In UTC, for the tests.
#[cfg(not(target_arch = "wasm32"))]
mod calendar {
    use super::Day;

    const DAY: f64 = 86_400_000.0;

    /// Days since 1970, counted from March so that the leap day is the last of a year.
    fn days((year, month, day): Day) -> i64 {
        let months = i64::from(year) * 12 + i64::from(month) - 3;
        let (year, month) = (months.div_euclid(12), months.rem_euclid(12));
        year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + (month * 153 + 2) / 5 + i64::from(day)
            - 719_469
    }
    pub fn date(day: Day, hour: i32, minute: i32, second: i32, ms: i32) -> f64 {
        days(day) as f64 * DAY + f64::from((hour * 60 + minute) * 60 + second) * 1000.0 + f64::from(ms)
    }
    pub fn day_of(at: f64) -> Day {
        let wanted = (at / DAY).floor() as i64;
        let mut year = 1970 + (wanted / 366) as i32;
        while days((year + 1, 1, 1)) <= wanted {
            year += 1;
        }
        let month = (1..=12).rev().find(|month| days((year, *month, 1)) <= wanted).unwrap_or(1);
        (year, month, (wanted - days((year, month, 1))) as i32 + 1)
    }
    pub fn weekday(at: f64) -> i32 {
        ((at / DAY).floor() as i64 + 3).rem_euclid(7) as i32 + 1
    }
    pub fn first_weekday() -> i32 {
        1
    }
    pub fn parse_freely(_text: &str) -> Option<f64> {
        None
    }
}

fn midnight(day: Day) -> f64 {
    date(day, 0, 0, 0, 0)
}

/// From midnight that day until the next.
fn day_period(at: f64) -> SearchDatePeriod {
    let (year, month, day) = day_of(at);
    SearchDatePeriod { start: midnight((year, month, day)), end: midnight((year, month, day + 1)) }
}

/// `yyyy-MM-dd` of today plus `days`.
pub fn format_day(now: f64, days: i32) -> String {
    let (year, month, day) = day_of(now);
    let (year, month, day) = day_of(midnight((year, month, day + days)));
    format!("{year:04}-{month:02}-{day:02}")
}

/// `yyyy-MM-dd'T'HH:mm`
pub fn format_minute(now: f64) -> String {
    let minutes = ((now - midnight(day_of(now))) / 60_000.0) as i32;
    format!("{}T{:02}:{:02}", format_day(now, 0), minutes / 60 % 24, minutes % 60)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchDatePeriod {
    pub start: f64,
    pub end: f64,
}

/// A text that is read from the left.
struct Reader<'a>(&'a str);
impl Reader<'_> {
    fn digits(&mut self, count: usize) -> Option<i32> {
        let digits = self.0.get(..count).filter(|digits| digits.bytes().all(|one| one.is_ascii_digit()))?;
        self.0 = &self.0[count..];
        digits.parse().ok()
    }
    fn skip(&mut self, one: char) -> bool {
        let rest = self.0.strip_prefix(one);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }
}

/// `HH:mm:ss.SSS`, from the right as short as wanted, and the zone behind it in minutes.
fn parse_time(text: &str) -> Option<([i32; 4], Option<i32>)> {
    let mut left = Reader(text);
    let mut time = [left.digits(2)?, 0, 0, 0];
    for part in 1..3 {
        let apart = left.skip(':');
        match left.digits(2) {
            Some(number) => time[part] = number,
            None if apart => return None,
            None => break,
        }
    }
    if left.skip('.') || left.skip(',') {
        let count = left.0.bytes().take_while(u8::is_ascii_digit).count();
        let digits = left.0.get(..count).filter(|digits| !digits.is_empty())?;
        time[3] = format!("{digits:0<3}").get(..3)?.parse().ok()?;
        left.0 = &left.0[count..];
    }
    let zone = match left.0.chars().next() {
        None => None,
        Some('Z' | 'z') => {
            left.0 = &left.0[1..];
            Some(0)
        }
        Some(sign @ ('+' | '-')) => {
            left.0 = &left.0[1..];
            let hours = left.digits(2)?;
            let minutes = if left.skip(':') || !left.0.is_empty() { left.digits(2)? } else { 0 };
            Some((hours * 60 + minutes) * if sign == '-' { -1 } else { 1 })
        }
        Some(_) => return None,
    };
    let fits = time[0] < 24 && time[1] < 60 && time[2] < 60 || time == [24, 0, 0, 0];
    (left.0.is_empty() && fits).then_some((time, zone))
}

/// `yyyy`, `yyyy-MM`, `yyyy-MM-dd`, also without the hyphens, or a year with its day (`yyyy-DDD`).
fn parse_day(text: &str) -> Option<Day> {
    let mut left = Reader(text);
    let year = left.digits(4)?;
    let hyphen = left.skip('-');
    if left.0.is_empty() {
        return (!hyphen).then_some((year, 1, 1));
    }
    let wanted = if left.0.len() == 3 {
        let day = left.digits(3)?;
        let found = day_of(midnight((year, 1, day)));
        return (day > 0 && found.0 == year).then_some(found);
    } else {
        let month = left.digits(2)?;
        let hyphen = left.skip('-');
        (year, month, if left.0.is_empty() && !hyphen { 1 } else { left.digits(2)? })
    };
    (left.0.is_empty() && day_of(midnight(wanted)) == wanted).then_some(wanted)
}

/// The dates of ISO 8601, except those that count weeks.
fn parse_iso(text: &str, now: f64) -> Option<f64> {
    let (day, time) = match text.split_once(['T', 't']) {
        Some(("", time)) => (day_of(now), time),
        Some((day, time)) => (parse_day(day)?, time),
        None if text.contains(':') => (day_of(now), text),
        None => return parse_day(text).map(midnight),
    };
    let ([hour, minute, second, ms], zone) = parse_time(time)?;
    let Some(zone) = zone else { return Some(date(day, hour, minute, second, ms)) };
    let days = base::time::utc_days(day.0, day.1, day.2) as f64;
    Some(days * 86_400_000.0 + f64::from((hour * 60 + minute - zone) * 60 + second) * 1000.0 + f64::from(ms))
}

fn parse_compact_date_time(input: &str, now: f64) -> Option<f64> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    if text.eq_ignore_ascii_case("now") {
        return Some(now);
    }
    let iso = text.replacen('_', "T", 1).replacen(' ', "T", 1);
    parse_iso(&iso, now).or_else(|| parse_freely(text))
}

/// A clock time stands behind the day, so exactly that moment is meant and not the day.
fn has_clock_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits_from = |from: usize| bytes[from..].iter().take_while(|one| one.is_ascii_digit()).count();
    bytes.iter().enumerate().filter(|(_, one)| matches!(one, b'T' | b'_' | b' ')).any(|(at, mark)| {
        let digits = digits_from(at + 1);
        let after = at + 1 + digits;
        let is_clock = matches!(digits, 1 | 2) && bytes.get(after) == Some(&b':') && digits_from(after + 1) >= 2;
        let is_last = after == bytes.len() && matches!(digits, 1 | 2 | 4..=6);
        let is_compact = *mark == b'T' && digits >= 4 && at >= 8 && digits_from(at - 8) == 8;
        is_clock || is_last || is_compact
    })
}

fn resolve_word(word: &str, now: f64) -> Option<SearchDatePeriod> {
    let (year, month, day) = day_of(now);
    let months = |year, month, count| SearchDatePeriod { start: midnight((year, month, 1)), end: midnight((year, month + count, 1)) };
    let first_of_week = || day - (weekday(now) - first_weekday()).rem_euclid(7);
    match word {
        "today" => return Some(day_period(now)),
        "yesterday" => return Some(day_period(midnight((year, month, day - 1)))),
        "week" => {
            let first = first_of_week();
            return Some(SearchDatePeriod { start: midnight((year, month, first)), end: midnight((year, month, first + 7)) });
        }
        "month" => return Some(months(year, month, 1)),
        "year" => return Some(months(year, 1, 12)),
        _ => {}
    }
    if let Some(index) = MONTH_NAMES.iter().position(|name| *name == word) {
        return Some(months(year, index as i32 + 1, 1));
    }
    if let Some(index) = WEEKDAY_NAMES.iter().position(|name| *name == word) {
        let offset = (index as i32 + 1 - first_weekday()).rem_euclid(7);
        return Some(day_period(midnight((year, month, first_of_week() + offset))));
    }
    let wanted: i32 = word.parse().ok().filter(|_| word.len() == 4 && word.bytes().all(|one| one.is_ascii_digit()))?;
    (YEAR_FLOOR..=year).contains(&wanted).then(|| months(wanted, 1, 12))
}

pub fn resolve_search_date_period(input: &str, now: f64) -> Option<SearchDatePeriod> {
    let text = input.trim();
    let word = text.to_lowercase();
    if word.is_empty() {
        return None;
    }
    if let Some(period) = resolve_word(&word, now) {
        return Some(period);
    }
    let instant = parse_compact_date_time(text, now)?;
    if word == "now" || has_clock_time(text) {
        return Some(SearchDatePeriod { start: instant, end: instant });
    }
    Some(day_period(instant))
}

/// `a..b`
pub fn split_range(value: &str) -> Option<(&str, &str)> {
    let mut parts = value.split("..");
    Some((parts.next()?, parts.next()?))
}

pub fn is_search_date_value(value: &str) -> bool {
    let now = base::time::now();
    let is_date = |text| resolve_search_date_period(text, now).is_some();
    split_range(value).map_or_else(|| is_date(value), |(lower, upper)| is_date(lower) && is_date(upper))
}

/// The end of a `during:`; a moment counts until the end of its day.
pub fn during_upper_bound(period: SearchDatePeriod) -> f64 {
    if period.end > period.start { period.end } else { day_period(period.start).end }
}

/// `90m`, `2d` and so on, in milliseconds.
pub fn parse_duration(input: &str) -> Option<f64> {
    let text = input.trim().to_lowercase();
    let unit_at = text.find(|one: char| !one.is_ascii_digit())?;
    let unit = match &text[unit_at..] {
        "ms" => 1.0,
        "s" => 1000.0,
        "m" => 60_000.0,
        "h" => 3_600_000.0,
        "d" => 86_400_000.0,
        "w" => 604_800_000.0,
        _ => return None,
    };
    text[..unit_at].parse::<f64>().ok().map(|number| number * unit)
}

pub fn is_duration(input: &str) -> bool {
    parse_duration(input).is_some()
}

pub fn match_search_date_words(term: &str, limit: usize, now: f64) -> Vec<String> {
    let needle = term.to_lowercase();
    let years = (YEAR_FLOOR..=day_of(now).0).rev().map(|year| year.to_string());
    let words = RELATIVE_DATE_WORDS.iter().map(|word| (*word).to_owned()).chain(years);
    let mut found: Vec<(u8, String)> = words
        .chain(MONTH_NAMES.iter().chain(&WEEKDAY_NAMES).map(|word| (*word).to_owned()))
        .filter_map(|word| {
            let rank = match () {
                _ if word == needle => 0,
                _ if word.starts_with(&needle) => 1,
                _ if fuzzy_search(&needle, &word) => 2,
                _ => return None,
            };
            Some((rank, word))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().take(limit).map(|(_, word)| word).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wednesday 23 December 2026, 14:30.
    fn now() -> f64 {
        date((2026, 12, 23), 14, 30, 0, 0)
    }
    fn period(text: &str) -> Option<(String, String)> {
        resolve_search_date_period(text, now()).map(|found| (format_minute(found.start), format_minute(found.end)))
    }
    fn days(from: &str, to: &str) -> Option<(String, String)> {
        Some((format!("{from}T00:00"), format!("{to}T00:00")))
    }

    #[test]
    fn words() {
        assert_eq!(period("today"), days("2026-12-23", "2026-12-24"));
        assert_eq!(period("Yesterday"), days("2026-12-22", "2026-12-23"));
        assert_eq!(period("week"), days("2026-12-21", "2026-12-28"));
        assert_eq!(period("december"), days("2026-12-01", "2027-01-01"));
        assert_eq!(period("sunday"), days("2026-12-27", "2026-12-28"));
        assert_eq!(period("2024"), days("2024-01-01", "2025-01-01"));
        assert_eq!(period("nothing"), None);
    }

    #[test]
    fn written_dates() {
        assert_eq!(period("2026-02-28"), days("2026-02-28", "2026-03-01"));
        assert_eq!(period("20260228"), days("2026-02-28", "2026-03-01"));
        assert_eq!(period("2026-02"), days("2026-02-01", "2026-02-02"));
        assert_eq!(period("2026-02-30"), None);
        let noon = Some(("2026-12-01T12:15".to_owned(), "2026-12-01T12:15".to_owned()));
        assert_eq!(period("2026-12-01T12:15"), noon);
        assert_eq!(period("2026-12-01_12:15"), noon);
        assert_eq!(period("20261201T1215"), noon);
        assert_eq!(period("2026-12-01T13:15+01:00"), noon);
    }

    #[test]
    fn durations_and_ranges() {
        assert_eq!((parse_duration("2d"), parse_duration("2 d"), parse_duration("d")), (Some(172_800_000.0), None, None));
        assert_eq!(split_range("a..b"), Some(("a", "b")));
        assert_eq!(match_search_date_words("mo", 10, now()), ["month", "monday"]);
    }
}
