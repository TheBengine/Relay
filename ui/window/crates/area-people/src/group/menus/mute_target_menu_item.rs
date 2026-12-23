// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/MuteTargetMenuItem.tsx, channel/components/MuteOptions.ts
// and lib/overlay/OverlayContextMenu.tsx (`getMutedText`)

use base::wire::{Field, MuteConfig, When};
use base::{time, tr};
use state::app::time_window_presets::{get_finite_time_window_presets, minutes_to_ms, time_window_for_label};
use state::user::date_formatting::get_formatted_date_time;
use ui::action_menu::context_menu_icons::MuteIcon;
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use view::prelude::*;

/// Text and milliseconds; `None` is until it is turned back on.
pub fn get_mute_duration_options() -> Vec<(Str, Option<f64>)> {
    let finite = get_finite_time_window_presets(false).into_iter();
    let finite = finite.filter_map(|preset| Some((time_window_for_label(preset.key)?, minutes_to_ms(preset.minutes))));
    finite.chain([(tr!("Until I turn it back on"), None)]).collect()
}

pub fn create_mute_config(duration: Option<f64>) -> Field<MuteConfig> {
    duration.map_or(Field::Null, |duration| {
        Field::Is(MuteConfig {
            selected_time_window: Field::Is(duration as i64),
            end_time: Field::Is(When::from_ms(time::now() + duration)),
            ..Default::default()
        })
    })
}

pub fn get_muted_text(is_muted: bool, config: Option<&MuteConfig>) -> Option<Str> {
    if !is_muted {
        return None;
    }
    match config.and_then(|config| config.end_time.value()).map(|at| at.ms()) {
        Some(end) if end <= time::now() => None,
        Some(end) => Some(tr!("Muted until {mutedUntil}", mutedUntil = get_formatted_date_time(end))),
        None => Some(tr!("Muted")),
    }
}

#[component]
pub fn MuteTargetMenuItem(
    show_unmute: bool,
    muted_text: Option<Str>,
    mute_label: Str,
    unmute_label: Str,
    on_mute: Callback<Option<f64>>,
    on_unmute: Callback<()>,
) -> Node {
    if show_unmute {
        return jsx! {
            <MenuItem icon={jsx! { <MuteIcon /> }} onClick={move || on_unmute.call(())} hint={muted_text.map_or(Node::Empty, |text| jsx! { <>{text}</> })}>
                {unmute_label}
            </MenuItem>
        };
    }
    let select = with!((on_mute) move |()| on_mute.call(None));
    let render = move || {
        let options = get_mute_duration_options().into_iter().map(|(label, value)| jsx! {
            <MenuItem key={value.map_or_else(|| "until".to_owned(), |value| value.to_string())}
                onClick={with!((on_mute) move || on_mute.call(value))}>
                {label}
            </MenuItem>
        });
        jsx! { <MenuGroup>{options.collect::<Vec<_>>()}</MenuGroup> }
    };
    jsx! { <SubMenu label={mute_label} onTriggerSelect={Callback::new(select)} render={render} /> }
}
