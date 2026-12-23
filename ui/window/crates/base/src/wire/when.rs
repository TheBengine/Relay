// SPDX-License-Identifier: AGPL-3.0-or-later

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// A point in time: milliseconds since 1970, what `new Date(text).getTime()` answers.
#[derive(Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct When(f64);

impl When {
    pub fn from_ms(ms: f64) -> Self {
        Self(ms.trunc())
    }
    pub fn ms(self) -> f64 {
        self.0
    }

    /// Reads `2026-12-23T06:50:09(.123456)(Z|+01:00)`; without a zone it is UTC, as the server means it.
    pub fn parse(text: &str) -> Option<Self> {
        let number = |from: usize, to: usize| -> Option<i64> {
            let part = text.get(from..to)?;
            part.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| part.parse().ok())?
        };
        let mark =
            |at: usize, marks: &[u8]| text.as_bytes().get(at).is_some_and(|b| marks.contains(b));
        if !mark(4, b"-") || !mark(7, b"-") {
            return None;
        }
        let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let mut ms = days(year, month, day) * 86_400_000;
        if text.len() == 10 {
            return Some(Self(ms as f64));
        }
        if !mark(10, b"Tt ") || !mark(13, b":") {
            return None;
        }
        ms += number(11, 13)? * 3_600_000 + number(14, 16)? * 60_000;
        let mut rest = &text[16..];
        if let Some(seconds) = rest.strip_prefix(':') {
            ms += number(17, 19)? * 1000;
            rest = &seconds[2..];
            if let Some(fraction) = rest.strip_prefix('.') {
                let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
                let thousandths: String = fraction[..digits]
                    .chars()
                    .chain("000".chars())
                    .take(3)
                    .collect();
                ms += thousandths.parse::<i64>().ok()?;
                rest = &fraction[digits..];
            }
        }
        let zone = match rest.as_bytes() {
            b"" | b"Z" | b"z" => 0,
            [sign @ (b'+' | b'-'), digits @ ..] => {
                let digits: Vec<i64> = digits
                    .iter()
                    .filter(|b| **b != b':')
                    .map(|b| i64::from(*b) - 48)
                    .collect();
                let [h1, h2, m1, m2] = digits[..] else {
                    return None;
                };
                let minutes = (h1 * 10 + h2) * 60 + m1 * 10 + m2;
                if *sign == b'-' {
                    -minutes
                } else {
                    minutes
                }
            }
            _ => return None,
        };
        Some(Self((ms - zone * 60_000) as f64))
    }

    /// `toISOString()`.
    pub fn iso(self) -> String {
        let ms = self.0 as i64;
        let (day, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
        let (y, m, d) = date(day);
        let (h, min, s, milli) = (
            rest / 3_600_000,
            rest / 60_000 % 60,
            rest / 1000 % 60,
            rest % 1000,
        );
        format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.{milli:03}Z")
    }
}

/// Days since 1970 of a date in the Gregorian calendar (Howard Hinnant's rule).
pub(crate) fn days(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}
fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (
        year + era * 400 + i64::from(month <= 2),
        month,
        of_year - (153 * m + 2) / 5 + 1,
    )
}

impl fmt::Debug for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.iso())
    }
}
impl Serialize for When {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.iso())
    }
}
/// A text or a number. An unreadable date is 1970 and never a reason to refuse the whole object.
impl<'de> Deserialize<'de> for When {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Read;
        impl serde::de::Visitor<'_> for Read {
            type Value = When;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a date")
            }
            fn visit_str<E>(self, text: &str) -> Result<When, E> {
                Ok(When::parse(text).unwrap_or_default())
            }
            fn visit_u64<E>(self, ms: u64) -> Result<When, E> {
                Ok(When(ms as f64))
            }
            fn visit_i64<E>(self, ms: i64) -> Result<When, E> {
                Ok(When(ms as f64))
            }
            fn visit_f64<E>(self, ms: f64) -> Result<When, E> {
                Ok(When::from_ms(ms))
            }
        }
        from.deserialize_any(Read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes() {
        for (text, ms, iso) in [
            ("1970-01-01T00:00:00Z", 0.0, "1970-01-01T00:00:00.000Z"),
            (
                "2026-12-23T06:50:09.123456Z",
                1_798_008_609_123.0,
                "2026-12-23T06:50:09.123Z",
            ),
            (
                "2024-02-29T23:59:59.5+01:00",
                1_709_247_599_500.0,
                "2024-02-29T22:59:59.500Z",
            ),
            (
                "2026-12-23",
                1_797_984_000_000.0,
                "2026-12-23T00:00:00.000Z",
            ),
            (
                "2026-12-23T06:50",
                1_798_008_600_000.0,
                "2026-12-23T06:50:00.000Z",
            ),
        ] {
            let when = When::parse(text).unwrap();
            assert_eq!((when.ms(), when.iso().as_str()), (ms, iso), "{text}");
        }
        for text in [
            "",
            "x",
            "2026-13-01",
            "2026-12-23T",
            "2026-12-23T06:50:0",
            "2026-12-23T06:50:09+1",
            "æøåæøåæøå",
        ] {
            assert_eq!(When::parse(text), None, "{text}");
        }
    }
}
