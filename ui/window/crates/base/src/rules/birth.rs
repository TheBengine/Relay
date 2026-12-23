// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/RegionalMinimumAge.ts

//! Dates of birth that somebody typed.

use crate::constants::regional_minimum_age::MAXIMUM_PLAUSIBLE_AGE;

const LEAST_PLAUSIBLE_AGE: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}
impl Day {
    pub fn is_real(self) -> bool {
        let leap = self.year % 4 == 0 && (self.year % 100 != 0 || self.year % 400 == 0);
        let days = match self.month {
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            1..=12 => 31,
            _ => 0,
        };
        (1..=days).contains(&self.day)
    }
    fn years_before(self, years: i32) -> Self {
        Self { year: self.year - years, ..self }
    }
}

/// `isPlausibleDateOfBirth`
pub fn is_plausible(birth: Day, today: Day) -> bool {
    birth.is_real() && birth < today && birth >= today.years_before(MAXIMUM_PLAUSIBLE_AGE as i32)
}

/// `isClearlyImpossibleDateOfBirth`
pub fn is_clearly_impossible(birth: Day, today: Day) -> bool {
    birth.is_real() && birth > today.years_before(LEAST_PLAUSIBLE_AGE)
}

#[test]
fn days() {
    let day = |year, month, day| Day { year, month, day };
    let today = day(2026, 12, 23);
    assert!(is_plausible(day(2000, 2, 29), today) && !is_plausible(day(1900, 2, 29), today));
    assert!(is_plausible(day(1906, 12, 23), today) && !is_plausible(day(1906, 12, 22), today));
    assert!(!is_plausible(today, today) && !day(2026, 13, 1).is_real() && !day(2026, 1, 0).is_real());
    assert!(is_clearly_impossible(day(2021, 12, 24), today) && !is_clearly_impossible(day(2021, 12, 23), today));
}
