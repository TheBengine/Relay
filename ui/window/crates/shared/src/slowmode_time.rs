// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SlowmodeIndicator.tsx

use base::time::local_number;

const SECONDS_PER_MINUTE: f64 = 60.0;
const SECONDS_PER_HOUR: f64 = 3600.0;

fn format_time_segment(value: f64, locale: &str) -> String {
    local_number(value, locale, r#"{"minimumIntegerDigits":2,"useGrouping":false}"#)
}

/// `hh:mm:ss`, without the hours when there are none.
pub fn format_slowmode_time(ms: f64, locale: &str) -> String {
    let total = (ms / 1000.0).ceil();
    let hours = (total / SECONDS_PER_HOUR).floor();
    let minutes = ((total % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE).floor();
    let short = format!("{}:{}", format_time_segment(minutes, locale), format_time_segment(total % 60.0, locale));
    if hours > 0.0 { format!("{}:{short}", format_time_segment(hours, locale)) } else { short }
}
