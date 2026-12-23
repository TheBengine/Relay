// SPDX-License-Identifier: AGPL-3.0-or-later

mod active_now_sidebar;
mod awaiting;
mod channel_members;
/// A status in one line, as the lists show it.
pub mod compact_member_custom_status;
mod guild_members_page;
mod lazy_member_list;
mod member_list_container;
mod member_list_group_header;
mod member_list_item;
mod member_list_metrics;
mod member_list_scroll_memory;
mod member_list_skeleton;
mod member_list_unavailable_fallback;
mod member_list_utils;
mod member_list_viewport_state_machine;
mod row_anchors;
mod use_active_friend_voice_states;
mod use_member_list_presence;
mod use_member_list_subscription;
/// Whether the members beside a channel are shown.
pub mod use_member_list_visible;

pub(crate) use awaiting::{is_member_list_typing, use_document_title};
pub use active_now_sidebar::ActiveNowSidebar;
pub use channel_members::ChannelMembers;

use guild_members_page::GuildMembersPage;
use state::{channels, guilds, slots};
use view::prelude::*;

pub fn register() {
    slots::CHANNEL_MEMBERS.fill(|channel| {
        let Some(channel) = channels().get_channel(channel) else { return Node::Empty };
        let guild = channel.guild_id.and_then(|guild| guilds().get_guild(guild));
        jsx! { <ChannelMembers guild={guild} channel={channel} /> }
    });
    slots::GUILD_MEMBERS_PAGE.fill(|guild| jsx! { <GuildMembersPage guildId={guild} /> });
}
