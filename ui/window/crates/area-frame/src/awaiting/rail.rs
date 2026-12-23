// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the rail asks of stores and controls that are still being written.

use crate::rail_preferences::{guild_folder_expanded, sidebar_preferences};
use base::{wire, Id};
use host::log::Logger;
pub use state::user::user_settings::GuildFolder;
use state::user::user_settings_commands;
use state::{user_settings, Channel, Guild};
use std::rc::Rc;
use ui::hooks_shared::Shared;

static LOG: Logger = Logger::new("GuildsLayout");

pub use state::guild::guild_list::OrganizedItem;

/// Asked anew only when one of the lists changes, so that what depends on it stays.
macro_rules! kept {
    ($name:ident: $ty:ty = $make:expr) => {{
        rx::store!(fn $name() -> rx::Computed<Shared<$ty>> = rx::Computed::new(|| Shared::from($make)););
        $name().get()
    }};
}
// features/guild/state/GuildList.ts: `getOrganizedGuildList()`
pub fn organized_guild_list() -> Shared<OrganizedItem> {
    kept!(organized: OrganizedItem = state::guild_list().get_organized_guild_list())
}
// features/guild/state/GuildList.ts: `visitingGuilds`
pub fn visiting_guilds() -> Shared<Rc<Guild>> {
    kept!(visiting: Rc<Guild> = state::guild_list().visiting_guilds())
}
// features/channel/state/Channels.ts: `dmChannels`
pub fn dm_channels() -> Shared<Rc<Channel>> {
    kept!(dms: Rc<Channel> = state::channels().dm_channels().to_vec())
}
// features/user/state/UserSettings.ts: `guildFolders`
pub fn guild_folders() -> Vec<GuildFolder> {
    user_settings().guild_folders().to_vec()
}
// features/user/commands/UserSettingsCommands.ts: `update({guildFolders})`
pub fn update_guild_folders(folders: Vec<GuildFolder>) {
    let sent = wire::UserSettings { guild_folders: wire::Field::Is(folders.iter().map(Into::into).collect()), ..Default::default() };
    view::spawn(async move {
        if let Err(error) = user_settings_commands::update(sent).await {
            LOG.error(format!("the order of the communities was not saved: {error}"));
        }
    });
}
// features/guild/state/GuildAvailability.ts: `totalUnavailableGuilds`
pub fn total_unavailable_guilds() -> usize {
    state::guild_availability().total_unavailable_guilds()
}
// features/guild/state/GuildFolderExpanded.ts: `expandedFolderIds`
pub fn expanded_folder_ids() -> Vec<i64> {
    guild_folder_expanded().expanded_folder_ids()
}
// features/guild/state/GuildReadState.ts: `mentionCountForGuild(id)`
pub fn mention_count_for_guild(guild: Id) -> u32 {
    super::rail_items::mention_count_for_guild(guild)
}
// features/guild/state/GuildReadState.ts: `guildIsUnread(id)`
pub fn guild_is_unread(guild: Id) -> bool {
    super::rail_items::guild_is_unread(guild)
}
// features/read_state/state/ReadStates.ts: `privateChannelVersion`
pub fn private_channel_version() -> u32 {
    state::read_states().private_channel_version()
}
// features/read_state/state/ReadStates.ts: `hasUnreadPrivateChannel(id)`
pub fn has_unread_private_channel(channel: Id) -> bool {
    state::read_states().has_unread_private_channel(channel)
}
// features/read_state/state/ReadStates.ts: `getPrivateChannelMentionCount(id)`
pub fn private_channel_mention_count(channel: Id) -> u32 {
    state::read_states().get_private_channel_mention_count(channel)
}
// features/user/state/UserGuildSettings.ts: `isChannelDirectlyMuted(null, id)`
pub fn is_private_channel_muted(channel: Id) -> bool {
    state::user_guild_settings().is_channel_directly_muted(None, channel)
}
// features/ui/state/SidebarPreferences.ts: `inlineDmsCollapsed`
pub fn inline_dms_collapsed() -> bool {
    sidebar_preferences().inline_dms_collapsed.get()
}
// features/app/state/RuntimeConfig.ts: `directMessagesDisabled`
pub fn direct_messages_disabled() -> bool {
    state::runtime_config().direct_messages_disabled()
}
// features/app/state/RuntimeConfig.ts: `singleCommunityEnabled`
pub fn single_community_enabled() -> bool {
    state::runtime_config().single_community_enabled()
}
// features/guild/state/HiddenGuildListButtons.ts: `helpButtonHidden`
pub fn help_button_hidden() -> bool {
    state::hidden_guild_list_buttons().help_button_hidden()
}
// features/app/state/Initialization.ts: `isStale`, the page is drawn from the last visit's state
pub fn is_restored_view() -> bool {
    state::initialization().is_stale()
}
