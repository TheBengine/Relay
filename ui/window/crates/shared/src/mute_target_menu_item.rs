// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/MuteTargetMenuItem.tsx

use crate::mute_options::get_mute_duration_options;
use ui::action_menu::context_menu_icons::MuteIcon;
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use view::prelude::*;

/// "Mute" with how long, or "Unmute". `on_mute` is told the milliseconds, `None` for ever.
#[component]
pub fn MuteTargetMenuItem(
    show_unmute: bool,
    muted_text: Option<Str>,
    mute_label: Str,
    unmute_label: Str,
    on_mute: Callback<Option<f64>>,
    on_unmute: Callback,
) -> Node {
    if show_unmute {
        return jsx! {
            <MenuItem icon={jsx! { <MuteIcon /> }} onClick={move || on_unmute.run()} hint={muted_text.unwrap_or_default()}>{unmute_label}</MenuItem>
        };
    }
    let render = with!((on_mute) move || {
        let items = get_mute_duration_options().into_iter().map(|(label, duration)| {
            let key: Str = duration.map_or("until".into(), |ms| ms.to_string().into());
            jsx! { <MenuItem key={key} onClick={with!((on_mute) move || on_mute.call(duration))}>{label}</MenuItem> }
        });
        jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
    });
    jsx! { <SubMenu label={mute_label} onTriggerSelect={move || on_mute.call(None)} render={render} /> }
}
