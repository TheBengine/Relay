// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelIndexPage.tsx

use super::channel_layout::use_id_param;
use super::channel_view::guild_channel_view::GuildChannelView;
use super::mature_content_channel_gate::MatureContentChannelGate;
use base::constants::channel_constants::channel_types::{GUILD_CATEGORY, GUILD_LINK};
use base::Id;
use router::use_location;
use state::channel::link_channel_commands::{open_link_channel, OpenLinkChannelOptions};
use state::guild::guild_mature_content_agree::MatureContentGateReason;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::{channels, guild_mature_content_agree, slots};
use view::prelude::*;

#[component]
pub fn ChannelIndexPage() -> Node {
    let pathname = use_location().pathname();
    let route_guild_id = use_id_param("guildId");
    let channel_id = use_id_param("channelId");
    let channel = channel_id.and_then(|id| channels().get_channel(id));
    let is_in_favorites = pathname.starts_with("/channels/@favorites");
    let own_guild_id = channel.as_ref().and_then(|channel| channel.guild_id);
    let derived_guild_id = if is_in_favorites { own_guild_id } else { route_guild_id.or(own_guild_id) };
    let is_link = channel.as_ref().is_some_and(|channel| channel.kind == GUILD_LINK);
    let link_gate_reason = if is_link {
        guild_mature_content_agree().get_gate_reason(channel_id, derived_guild_id)
    } else {
        MatureContentGateReason::None
    };
    let show_link_gate = link_gate_reason != MatureContentGateReason::None;
    use_effect(
        (channel_id, channel.clone(), route_guild_id, is_in_favorites, show_link_gate),
        with!((channel) move || {
            let Some(channel) = channel.filter(|channel| matches!(channel.kind, GUILD_CATEGORY | GUILD_LINK)) else { return };
            if channel.kind == GUILD_LINK {
                if show_link_gate {
                    return;
                }
                open_link_channel(&channel, OpenLinkChannelOptions { skip_gate: true });
            }
            let fallback = route_guild_id.or(is_in_favorites.then_some(Id::FAVORITES));
            if fallback.is_some() {
                select_channel(fallback, None, None, NavigationMode::Replace);
            }
        }),
    );
    let Some(channel_id) = channel_id else { return Node::Empty };
    if show_link_gate {
        return jsx! { <MatureContentChannelGate channelId={channel_id} guildId={derived_guild_id} reason={link_gate_reason} /> };
    }
    match &channel {
        Some(channel) if matches!(channel.kind, GUILD_CATEGORY | GUILD_LINK) => Node::Empty,
        Some(channel) if channel.is_private() => slots::DM_CHANNEL_VIEW.call(channel_id),
        _ => jsx! { <GuildChannelView channelId={channel_id} guildId={derived_guild_id} /> },
    }
}
