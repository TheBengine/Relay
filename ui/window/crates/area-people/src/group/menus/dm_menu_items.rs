// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/DMMenuItems.tsx

use shared::mute_options::{create_mute_config, get_muted_text};
use shared::mute_target_menu_item::MuteTargetMenuItem;
use base::tr;
use base::wire::{ChannelOverride, Field};
use state::channel::channel_utils;
use state::user::user_guild_settings_commands::update_channel_override;
use state::{user_guild_settings, Channel};
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn MuteDMMenuItem(channel: Rc<Channel>, on_close: Callback<()>) -> Node {
    let id = channel.id;
    let over = user_guild_settings().get_channel_override(None, id);
    let is_muted = over.as_ref().is_some_and(|over| over.muted);
    let muted_text = get_muted_text(is_muted, over.as_ref().and_then(|over| over.mute_config.as_ref()));
    let name = channel_utils::get_dm_display_name(&channel);
    let label = if channel.is_dm() { format!("@{name}").into() } else { name };
    let set = Callback::new(move |(muted, mute_config)| {
        let updates = ChannelOverride { muted: Field::Is(muted), mute_config, ..Default::default() };
        update_channel_override(None, id, Some(&updates), true);
        on_close.call(());
    });
    jsx! {
        <MuteTargetMenuItem
            showUnmute={is_muted}
            mutedText={muted_text}
            muteLabel={tr!("Mute {displayLabel}", displayLabel = label.clone())}
            unmuteLabel={tr!("Unmute {displayLabel}", displayLabel = label)}
            onMute={Callback::new(with!((set) move |duration| set.call((true, create_mute_config(duration)))))}
            onUnmute={Callback::new(move |()| set.call((false, Field::Null)))}
        />
    }
}
