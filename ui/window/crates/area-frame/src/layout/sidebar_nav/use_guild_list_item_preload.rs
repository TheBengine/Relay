// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/UseGuildListItemPreload.ts

use crate::awaiting::rail_items::{guild_channels, is_viewable_channel, request_guild_counts, selected_channel_id};
use crate::hooks::use_channel_hover_preload::{use_channel_hover_preload, ChannelHoverPreload};
use base::constants::channel_constants::channel_types;
use base::Id;
use state::{channels, Guild};
use view::prelude::*;

/// Fetches the messages of the channel a click would open. Returns what does so at once, and that channel.
pub fn use_guild_list_item_preload(guild: &Guild, is_hovering: bool, is_sorting_list: bool) -> (Callback, Option<Id>) {
    let guild_id = guild.id;
    let selected_channel_id = selected_channel_id(guild_id);
    let selected_channel = selected_channel_id.and_then(|id| channels().get_channel(id));
    let is_page = |kind| !matches!(kind, channel_types::GUILD_CATEGORY | channel_types::GUILD_LINK);
    let preload_target_channel = selected_channel
        .filter(|channel| channel.guild_id == Some(guild_id) && is_page(channel.kind))
        .or_else(|| guild_channels(guild_id).iter().find(|channel| is_viewable_channel(channel)).cloned());
    let ChannelHoverPreload { schedule_channel_preload, cancel_channel_preload, preload_channel_now } =
        use_channel_hover_preload(preload_target_channel, Some(guild_id), !guild.unavailable && !is_sorting_list);
    let is_wanted = !is_sorting_list && is_hovering;
    use_effect((cancel_channel_preload.clone(), schedule_channel_preload.clone(), is_wanted), move || {
        if !is_wanted {
            cancel_channel_preload.run();
            return None;
        }
        schedule_channel_preload.run();
        Some(move || cancel_channel_preload.run())
    });
    use_effect((guild_id, is_wanted), move || {
        is_wanted.then(|| Timer::after(250, move || request_guild_counts(guild_id)))
    });
    (preload_channel_now, selected_channel_id)
}
