// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/components/AudioLevelMeter.tsx

use css::AudioLevelMeter as styles;
use view::prelude::*;

const BAR_COUNT: u32 = 20;

/// `level` from 0 to 1.
#[component]
pub fn AudioLevelMeter(level: f64, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    let level = level.clamp(0.0, 1.0);
    let bars = (0..BAR_COUNT).map(|index| {
        let normalized = f64::from(index + 1) / f64::from(BAR_COUNT);
        let is_active = level >= normalized;
        let height = (28.0 + normalized * 72.0).round().max(22.0);
        let bias = f64::from(index) / f64::from(BAR_COUNT - 1);
        let hue = 124.0 - bias * 124.0;
        let bar = if is_active {
            style! {
                "height" => format!("{height}%"),
                "--bar-top" => format!("hsl({hue} 94% {}%)", 62.0 - bias * 8.0),
                "--bar-bottom" => format!("hsl({} 90% {}%)", (hue - 8.0).max(0.0), 42.0 - bias * 10.0),
            }
        } else {
            style! { "height" => format!("{height}%") }
        };
        jsx! {
            <span key={index} className={styles::bar} data-active={if is_active { "true" } else { "false" }} style={bar}
                data-flx={format!("user.audio-level-meter.bar--{index}")} />
        }
    });
    jsx! {
        <div className={cx![styles::track, class_name]} data-flx="user.audio-level-meter.track" {..rest}>{bars.collect::<Vec<_>>()}</div>
    }
}
