// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/i18n/utils/RateLimitDuration.ts

use base::tr;
use view::Str;

/// "2 minutes and 1 second"
pub fn format_rate_limit_duration(retry_after_seconds: f64) -> Str {
    let total = retry_after_seconds.ceil().max(1.0) as u64;
    let (minutes, seconds) = (total / 60, total % 60);
    if minutes == 0 {
        tr!("{seconds, plural, one {# second} other {# seconds}}", seconds = seconds)
    } else if seconds == 0 {
        tr!("{minutes, plural, one {# minute} other {# minutes}}", minutes = minutes)
    } else {
        tr!(
            "{minutes, plural, one {# minute} other {# minutes}} and {seconds, plural, one {# second} other {# seconds}}",
            minutes = minutes,
            seconds = seconds
        )
    }
}
