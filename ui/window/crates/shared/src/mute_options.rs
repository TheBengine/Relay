// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MuteOptions.ts and the words of lib/overlay/OverlayContextMenu.tsx

use base::constants::notification_constants::message_notifications;
use base::wire::{Field, MuteConfig, When};
use base::{time, tr, Str};
use state::app::time_window_presets::{get_finite_time_window_presets, minutes_to_ms, time_window_for_label};
use state::user::date_formatting::get_formatted_date_time;

/// The words and the milliseconds of each choice; `None` is for ever and stands last.
pub fn get_mute_duration_options() -> Vec<(Str, Option<f64>)> {
    let presets = get_finite_time_window_presets(false);
    let finite = presets.iter().filter_map(|preset| Some((time_window_for_label(preset.key)?, minutes_to_ms(preset.minutes))));
    finite.chain([(tr!("Until I turn it back on"), None)]).collect()
}

pub fn create_mute_config(duration: Option<f64>) -> Field<MuteConfig> {
    match duration {
        None => Field::Null,
        Some(ms) => Field::Is(MuteConfig {
            selected_time_window: Field::Is(ms as i64),
            end_time: Field::Is(When::from_ms(time::now() + ms)),
        }),
    }
}

pub fn get_muted_text(is_muted: bool, config: Option<&MuteConfig>) -> Option<Str> {
    if !is_muted {
        return None;
    }
    let Some(end) = config.and_then(|config| config.end_time.cloned()).map(|end| end.ms()) else { return Some(tr!("Muted")) };
    (end > time::now()).then(|| tr!("Muted until {mutedUntil}", mutedUntil = get_formatted_date_time(end)))
}

pub fn get_notification_settings_label(level: i64) -> Option<Str> {
    Some(match level {
        message_notifications::ALL_MESSAGES => tr!("All messages"),
        message_notifications::ONLY_MENTIONS => tr!("Only mentions"),
        message_notifications::NO_MESSAGES => tr!("Nothing"),
        message_notifications::INHERIT => tr!("Use category default"),
        _ => return None,
    })
}
