// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/HolidayClassUtils.ts

use view::js_sys::Date;

/// Name, first and last day, as month * 100 + day.
#[rustfmt::skip]
const HOLIDAYS: &[(&str, u32, u32)] = &[
    ("new-years-day", 101, 101),
    ("india-republic-day", 126, 126),
    ("valentines-day", 214, 214),
    ("intl-womens-day", 308, 308),
    ("pi-day", 314, 314),
    ("st-patricks-day", 317, 317),
    ("greece-independence", 325, 325),
    ("april-fools", 401, 401),
    ("earth-day", 422, 422),
    ("netherlands-kings-day", 427, 427),
    ("south-africa-freedom-day", 427, 427),
    ("vietnam-reunification", 430, 430),
    ("may-day", 501, 501),
    ("labour-day", 501, 501),
    ("polish-constitution-day", 503, 503),
    ("star-wars-day", 504, 504),
    ("japan-childrens-day", 505, 505),
    ("cinco-de-mayo", 505, 505),
    ("norway-constitution-day", 517, 517),
    ("towel-day", 525, 525),
    ("pride-month", 601, 630),
    ("italian-republic-day", 602, 602),
    ("denmark-constitution-day", 605, 605),
    ("sweden-national-day", 606, 606),
    ("portugal-day", 610, 610),
    ("russia-day", 612, 612),
    ("iceland-national-day", 617, 617),
    ("juneteenth", 619, 619),
    ("stonewall-day", 628, 628),
    ("canada-day", 701, 701),
    ("us-independence-day", 704, 704),
    ("japan-tanabata", 707, 707),
    ("argentina-independence", 709, 709),
    ("bastille-day", 714, 714),
    ("colombia-independence", 720, 720),
    ("belgium-national-day", 721, 721),
    ("egypt-revolution-day", 723, 723),
    ("swiss-national-day", 801, 801),
    ("india-independence-day", 815, 815),
    ("korea-liberation-day", 815, 815),
    ("hungary-state-foundation", 820, 820),
    ("ukraine-independence", 824, 824),
    ("vietnam-national-day", 902, 902),
    ("brazil-independence", 907, 907),
    ("mexico-independence", 916, 916),
    ("chile-fiestas-patrias", 918, 918),
    ("talk-like-a-pirate-day", 919, 919),
    ("south-africa-heritage-day", 924, 924),
    ("czech-statehood", 928, 928),
    ("china-national-day", 1001, 1001),
    ("india-gandhi-jayanti", 1002, 1002),
    ("german-unity-day", 1003, 1003),
    ("korea-foundation-day", 1003, 1003),
    ("korea-hangul-day", 1009, 1009),
    ("spain-hispanic-day", 1012, 1012),
    ("back-to-the-future-day", 1021, 1021),
    ("turkey-republic-day", 1029, 1029),
    ("halloween", 1031, 1031),
    ("dia-de-los-muertos", 1101, 1102),
    ("japan-culture-day", 1103, 1103),
    ("remembrance-day", 1111, 1111),
    ("us-veterans-day", 1111, 1111),
    ("finland-independence", 1206, 1206),
    ("human-rights-day", 1210, 1210),
    ("christmas-eve", 1224, 1224),
    ("christmas", 1225, 1225),
    ("christmastide", 1225, 1226),
    ("boxing-day", 1226, 1226),
    ("new-years-eve", 1231, 1231),
];

pub fn active_holiday_slugs(date: &Date) -> Vec<&'static str> {
    let day = (date.get_month() + 1) * 100 + date.get_date();
    HOLIDAYS.iter().filter(|(_, first, last)| (*first..=*last).contains(&day)).map(|(slug, ..)| *slug).collect()
}

pub fn milliseconds_until_next_local_midnight(now: &Date) -> f64 {
    let next = Date::new_with_year_month_day(now.get_full_year(), now.get_month() as i32, now.get_date() as i32 + 1);
    (next.get_time() - now.get_time()).max(1000.0)
}
