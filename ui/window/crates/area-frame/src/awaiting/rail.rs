// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the rail asks of stores and controls that are still being written.

use crate::layout::guilds_layout::rows::GuildDragItem;
use base::Id;
use state::{Channel, Guild};
use std::rc::Rc;
use ui::hooks_shared::Shared;
use view::prelude::*;

/// features/user/state/UserSettings.ts
#[derive(Clone, PartialEq, Debug)]
pub struct GuildFolder {
    /// `UNCATEGORIZED_FOLDER_ID` holds those in no folder.
    pub id: Option<i64>,
    pub name: Option<Str>,
    pub color: Option<u32>,
    pub flags: u32,
    pub icon: Str,
    pub guild_ids: Vec<Id>,
}

/// features/guild/state/GuildList.ts
#[derive(Clone)]
pub enum OrganizedItem {
    Folder { folder: Rc<GuildFolder>, guilds: Rc<[Rc<Guild>]> },
    Guild(Rc<Guild>),
}

thread_local! {
    // The same empty lists each time, as the stores answer the same list while nothing changes.
    static NO_ITEMS: Shared<OrganizedItem> = Shared::default();
    static NO_GUILDS: Shared<Rc<Guild>> = Shared::default();
    static NO_CHANNELS: Shared<Rc<Channel>> = Shared::default();
    static GUILD_LIST_SCROLL_TOP: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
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
// features/guild/state/GuildFolderExpanded.ts: `isExpanded(id)`
pub fn is_folder_expanded(_folder: i64) -> bool {
    false
}
// features/guild/state/GuildFolderExpanded.ts: `expandedFolderIds`
pub fn expanded_folder_ids() -> Vec<i64> {
    Vec::new()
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
// features/ui/state/Dimension.ts: `currentGuildListDimensions().scrollTop`
pub fn guild_list_scroll_top() -> f64 {
    GUILD_LIST_SCROLL_TOP.with(std::cell::Cell::get)
}
// features/ui/commands/DimensionCommands.ts: `updateGuildListScroll(scrollTop)`
pub fn update_guild_list_scroll(scroll_top: f64) {
    GUILD_LIST_SCROLL_TOP.with(|kept| kept.set(scroll_top));
}

// react-dnd's `useDragLayer`: is a community or a folder being dragged?
pub fn use_is_dragging_guild_item() -> bool {
    false
}

/// What `useDrop` answers.
pub struct GuildDropTarget {
    pub is_over: bool,
    pub can_drop: bool,
    pub drop_ref: Callback<Option<web::Element>>,
}
// react-dnd's `useDrop` for `GUILD_ITEM` and `GUILD_FOLDER`; `dropped` only after `can_drop` said yes
pub fn use_guild_drop(
    can_drop: impl Fn(&GuildDragItem) -> bool + 'static,
    dropped: impl Fn(GuildDragItem) + 'static,
) -> GuildDropTarget {
    let _ = (can_drop, dropped);
    GuildDropTarget { is_over: false, can_drop: false, drop_ref: use_callback((), |_| ()) }
}

// features/ui/tooltip/Tooltip.tsx, with position="right" type="error" maxWidth="xl" size="large"
#[component]
pub fn OutageTooltip(text: Str, children: Node, #[rest] rest: Attrs) -> Node {
    jsx! { <ui::Tooltip text={text} {..rest}>{children}</ui::Tooltip> }
}
