// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/RelativeDayLabels.ts

use base::time::relative;

/// "yesterday", "in 3 days".
pub fn relative_day_label_lower(locale: &str, day_offset: i32) -> String {
    relative(f64::from(day_offset), "day", locale, r#"{"numeric":"auto"}"#)
}

pub fn relative_day_label_capitalized(locale: &str, day_offset: i32) -> String {
    let label = relative_day_label_lower(locale, day_offset);
    let mut rest = label.chars();
    let first: String = rest.next().into_iter().collect();
    String::from(js_sys::JsString::from(first).to_locale_upper_case(Some(locale))) + rest.as_str()
}
