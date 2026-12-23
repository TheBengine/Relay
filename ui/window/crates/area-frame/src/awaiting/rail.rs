// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the rail asks of stores and controls that are still being written.

pub use base::wire::GuildFolder;
use base::Id;
use state::{Channel, Guild};
use std::rc::Rc;
use ui::hooks_shared::Shared;

/// features/guild/state/GuildList.ts
#[derive(Clone)]
pub enum OrganizedItem {
    Folder { folder: Rc<GuildFolder>, guilds: Vec<Rc<Guild>> },
    Guild(Rc<Guild>),
}

thread_local! {
    // The same empty lists each time, as the stores answer the same list while nothing changes.
    static NO_ITEMS: Shared<OrganizedItem> = Shared::default();
    static NO_GUILDS: Shared<Rc<Guild>> = Shared::default();
    static NO_CHANNELS: Shared<Rc<Channel>> = Shared::default();
}

// features/guild/state/GuildList.ts: `getOrganizedGuildList()`
pub fn organized_guild_list() -> Shared<OrganizedItem> {
    NO_ITEMS.with(Shared::clone)
}
// features/guild/state/GuildList.ts: `visitingGuilds`
pub fn visiting_guilds() -> Shared<Rc<Guild>> {
    NO_GUILDS.with(Shared::clone)
}
// features/channel/state/Channels.ts: `dmChannels`
pub fn dm_channels() -> Shared<Rc<Channel>> {
    NO_CHANNELS.with(Shared::clone)
}
// features/user/state/UserSettings.ts: `guildFolders`
pub fn guild_folders() -> Vec<GuildFolder> {
    Vec::new()
}
// features/user/commands/UserSettingsCommands.ts: `update({guildFolders})`
pub fn update_guild_folders(_folders: Vec<GuildFolder>) {}
// features/guild/state/GuildAvailability.ts: `totalUnavailableGuilds`
pub fn total_unavailable_guilds() -> usize {
    0
}
// features/guild/state/GuildFolderExpanded.ts: `expandedFolderIds`
pub fn expanded_folder_ids() -> Vec<i64> {
    super::rail_items::expanded_folder_ids()
}
// features/guild/state/GuildReadState.ts: `mentionCountForGuild(id)`
pub fn mention_count_for_guild(_guild: Id) -> u32 {
    0
}
// features/guild/state/GuildReadState.ts: `guildIsUnread(id)`
pub fn guild_is_unread(_guild: Id) -> bool {
    false
}
// features/read_state/state/ReadStates.ts: `privateChannelVersion`
pub fn private_channel_version() -> u64 {
    0
}
// features/read_state/state/ReadStates.ts: `hasUnreadPrivateChannel(id)`
pub fn has_unread_private_channel(_channel: Id) -> bool {
    false
}
// features/read_state/state/ReadStates.ts: `getPrivateChannelMentionCount(id)`
pub fn private_channel_mention_count(_channel: Id) -> u32 {
    0
}
// features/user/state/UserGuildSettings.ts: `isChannelDirectlyMuted(null, id)`
pub fn is_private_channel_muted(_channel: Id) -> bool {
    false
}
// features/ui/state/SidebarPreferences.ts: `inlineDmsCollapsed`
pub fn inline_dms_collapsed() -> bool {
    false
}
// features/app/state/RuntimeConfig.ts: `directMessagesDisabled`
pub fn direct_messages_disabled() -> bool {
    false
}
// features/app/state/RuntimeConfig.ts: `singleCommunityEnabled`
pub fn single_community_enabled() -> bool {
    false
}
// features/guild/state/HiddenGuildListButtons.ts: `helpButtonHidden`
pub fn help_button_hidden() -> bool {
    false
}
// features/app/state/Initialization.ts: `isStale`, the page is drawn from the last visit's state
pub fn is_restored_view() -> bool {
    false
}
