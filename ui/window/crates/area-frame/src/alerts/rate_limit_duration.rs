// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/i18n/utils/RateLimitDuration.ts

use base::{texts, tr, Str};

pub const RATE_LIMITED_DURATION_BODY: &str = "You're being rate limited. Wait {duration} before trying again.";

pub fn format_rate_limit_duration(retry_after_seconds: f64) -> Str {
    let total_seconds = retry_after_seconds.ceil().max(1.0) as u32;
    let (minutes, seconds) = (total_seconds / 60, total_seconds % 60);
    if minutes == 0 {
        tr!(texts::SECONDS_DURATION_PLURAL, seconds = seconds)
    } else if seconds == 0 {
        tr!(texts::MINUTES_DURATION_PLURAL, minutes = minutes)
    } else {
        tr!(texts::MINUTES_AND_SECONDS_DURATION, minutes = minutes, seconds = seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::format_rate_limit_duration;

    #[test]
    fn durations() {
        let said = [0.0, 1.2, 60.0, 120.0].map(format_rate_limit_duration);
        assert_eq!(said, ["1 second", "2 seconds", "1 minute", "2 minutes"].map(base::Str::from));
        let both = format_rate_limit_duration(90.0);
        assert!(both.contains('1') && both.contains("30"), "{both}");
    }
}
