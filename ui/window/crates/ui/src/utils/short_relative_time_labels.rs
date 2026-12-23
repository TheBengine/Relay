// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/ShortRelativeTimeLabels.ts

use base::time::{now, short_relative, Unit};
use base::tr;

/// "now", "5m", "3h". With `least_minute` it begins at "1m".
pub fn format_short_relative_time(timestamp: f64, least_minute: bool) -> String {
    let (unit, count) = short_relative(timestamp, now(), least_minute);
    let label = match unit {
        Unit::Now => tr!("now"),
        Unit::Minute => tr!("{count}m", count = count),
        Unit::Hour => tr!("{count}h", count = count),
        Unit::Day => tr!("{count}d", count = count),
        Unit::Week => tr!("{count}w", count = count),
        Unit::Month => tr!("{count}mo", count = count),
        Unit::Year => tr!("{count}y", count = count),
    };
    label.to_string()
}
