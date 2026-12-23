// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the rows of the rail and the hooks beside them still wait for.

pub use shared::controls::*;
pub use shared::use_hover::use_hover;

use crate::rail_preferences::{guild_folder_expanded, sidebar_preferences};
use base::constants::channel_constants::GUILD_TEXT_BASED_CHANNEL_TYPES;
use base::constants::user_constants::relationship_types;
use base::perm::Permissions;
use base::wire::VoiceState;
use base::Id;
use state::channel::channel_utils;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::user::{avatar_utils, nickname_utils};
use state::{slots, Channel, Guild, User};
use std::rc::Rc;
use ui::keybind_hint::keybind_utils::KeyCombo;
use view::prelude::*;

// ---- navigation ----

/// state: SelectedChannel.selectedChannelIds.get(guildId)
pub fn selected_channel_id(guild: Id) -> Option<Id> {
    state::selected_channel().selected_channel_ids().get(&guild)
}
/// state: SelectedChannel.getValidatedFavoritesChannel
pub fn validated_favorites_channel() -> Option<Id> {
    state::selected_channel().get_validated_favorites_channel()
}
/// state: NavigationCommands.selectChannel, without its question before leaving a page.
pub fn select_channel(guild: Id, channel: Option<Id>) {
    navigation_commands::select_channel(Some(guild), channel, None, NavigationMode::Push);
}
/// state: NavigationCommands.selectGuild, without looking for the community's first channel.
pub fn select_guild(guild: Id, channel: Option<Id>) {
    navigation_commands::select_guild(guild, channel, NavigationMode::Push);
}

// ---- channels, communities, people ----

/// state: Channels.dmChannels
pub fn dm_channels() -> Rc<[Rc<Channel>]> {
    state::channels().dm_channels()
}
/// state: Channels.getGuildChannels
pub fn guild_channels(guild: Id) -> Rc<[Rc<Channel>]> {
    state::channels().get_guild_channels(guild)
}
/// state: ChannelShared.filterViewableChannels
pub fn is_viewable_channel(channel: &Channel) -> bool {
    GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind)
}
/// state: ThreadGuilds.isActive
pub fn are_threads_active(guild: Option<Id>) -> bool {
    state::thread_guilds().is_active(guild)
}
/// state: Permission.can(permission, channel)
pub fn can_in_channel(asked: Permissions, channel: &Channel) -> bool {
    state::permission().can(asked, channel)
}
/// state: Permission.can(permission, guild)
pub fn can_in_guild(asked: Permissions, guild: &Guild) -> bool {
    state::permission().can(asked, guild)
}
/// state: ChannelUtils.getDMDisplayName
pub fn dm_display_name(channel: &Channel) -> Str {
    channel_utils::get_dm_display_name(channel)
}
/// state: NicknameUtils.getNickname
pub fn nickname(user: &User, guild: Option<Id>, channel: Option<Id>) -> Str {
    nickname_utils::get_nickname(user, guild, channel)
}

pub use state::guild::guild_count::GuildCounts;
/// state: GuildCount.getCounts
pub fn guild_counts(guild: Id) -> Option<GuildCounts> {
    state::guild_count().get_counts(guild)
}
/// state: GuildCount.requestCounts(guildId, {force: false})
pub fn request_guild_counts(guild: Id) {
    state::guild_count().request_counts(guild, false, None);
}
/// state: MemberSidebar.getLiveOnlineCount
pub fn live_online_count(guild: Id) -> Option<u32> {
    state::member_sidebar().get_live_online_count(guild)
}

/// state: GuildFolderExpanded.isExpanded, which is also kept between two starts.
pub fn is_folder_expanded(folder: i64) -> bool {
    guild_folder_expanded().is_expanded(folder)
}
/// state: GuildFolderExpanded.expandedFolderIds
pub fn expanded_folder_ids() -> Vec<i64> {
    guild_folder_expanded().expanded_folder_ids()
}
/// state: GuildFolderExpanded.toggleExpanded
pub fn toggle_folder_expanded(folder: i64) {
    guild_folder_expanded().toggle_expanded(folder);
}

/// state: AvatarUtils.getGuildRailIconURL; empty without an icon.
pub fn guild_rail_icon_url(guild: &Guild, animated: bool) -> Str {
    avatar_utils::get_guild_rail_icon_url(guild.id, guild.icon.as_deref(), animated)
}
/// state: AvatarUtils.getGuildBannerURL; empty without a banner.
pub fn guild_banner_url(guild: &Guild, animated: bool) -> Str {
    avatar_utils::get_guild_banner_url(guild.id, guild.banner.as_deref(), animated)
}
/// AssetImageGeometry.clampWideAssetAspectRatio: 16:9 to 32:9.
pub fn clamp_wide_asset_aspect_ratio(aspect_ratio: f64) -> f64 {
    aspect_ratio.clamp(16.0 / 9.0, 32.0 / 9.0)
}

// ---- unread ----

/// state: GuildReadState.guildIsUnread
pub fn guild_is_unread(_guild: Id) -> bool {
    false
}
/// state: GuildReadState.mentionCountForGuild
pub fn mention_count_for_guild(_guild: Id) -> u32 {
    0
}
/// state: ReadStates.hasUnread
pub fn has_unread(_channel: Id) -> bool {
    false
}
/// state: ReadStates.getUnreadCount
pub fn unread_count(_channel: Id) -> u32 {
    0
}
/// state: ReadStates.getMentionCount
pub fn mention_count(_channel: Id) -> u32 {
    0
}
/// state: Relationships.getRelationships, those of `INCOMING_REQUEST`
pub fn incoming_friend_request_count() -> u32 {
    let all = state::relationships().get_relationships();
    all.iter().filter(|known| known.kind == relationship_types::INCOMING_REQUEST).count() as u32
}

/// `components/layout/utils/ChannelUnreadState.ts`, which the channel lists use too.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ChannelUnreadState {
    pub has_unread_messages: bool,
    pub has_mentions: bool,
    pub is_highlight: bool,
    pub should_show_unread_indicator: bool,
    pub is_unread_indicator_muted: bool,
    pub has_visible_unread: bool,
}
/// `getChannelUnreadState` with `unreadBadgesLevel: null`, all that direct messages need.
pub fn channel_unread_state(has_unread: bool, mentions: u32, is_muted: bool, shows_faded: bool) -> ChannelUnreadState {
    let has_mentions = mentions > 0;
    let should_show_unread_indicator = has_unread && (!is_muted || shows_faded);
    ChannelUnreadState {
        has_unread_messages: has_unread,
        has_mentions,
        is_highlight: has_mentions || (has_unread && !is_muted),
        should_show_unread_indicator,
        is_unread_indicator_muted: should_show_unread_indicator && is_muted,
        has_visible_unread: has_mentions || should_show_unread_indicator,
    }
}

// ---- settings ----

/// state: UserGuildSettings.getSettingsForScope: `muted`, and `mute_config.end_time` in milliseconds
pub fn guild_mute(guild: Id) -> (bool, Option<f64>) {
    let settings = state::user_guild_settings().get_settings_for_scope(Some(guild));
    (settings.muted, settings.mute_config.as_ref().and_then(|config| config.end_time.value().map(|end| end.ms())))
}
/// state: UserGuildSettings.isChannelDirectlyMuted(null, channelId)
pub fn is_dm_directly_muted(channel: Id) -> bool {
    state::user_guild_settings().is_channel_directly_muted(None, channel)
}
/// state: SidebarPreferences.inlineDmsCollapsed
pub fn inline_dms_collapsed() -> bool {
    sidebar_preferences().inline_dms_collapsed.get()
}
/// state: SidebarPreferences.showCollapsedUnreadDmsBadge
pub fn show_collapsed_unread_dms_badge() -> bool {
    sidebar_preferences().show_collapsed_unread_dms_badge.get()
}
/// state: SidebarPreferences.showIncomingFriendRequestBadge
pub fn show_incoming_friend_request_badge() -> bool {
    sidebar_preferences().show_incoming_friend_request_badge.get()
}
/// state: RuntimeConfig.directMessagesDisabled
pub fn direct_messages_disabled() -> bool {
    state::runtime_config().direct_messages_disabled()
}
/// state: RuntimeConfig.friendsDisabled
pub fn friends_disabled() -> bool {
    state::runtime_config().friends_disabled()
}
/// state: RuntimeConfig.personalNotesEnabled
pub fn personal_notes_enabled() -> bool {
    state::runtime_config().personal_notes_enabled()
}
/// state: RuntimeConfig.singleCommunityEnabled
pub fn single_community_enabled() -> bool {
    state::runtime_config().single_community_enabled()
}
/// state: Theme.effectiveTheme === ThemeTypes.LIGHT
pub fn is_light_theme() -> bool {
    ui_base::theme::theme().effective_theme() == ui_base::theme::ThemeType::Light
}
/// state: UserSettings.getGifAutoPlay
pub fn get_gif_auto_play() -> bool {
    state::user_settings().get_gif_auto_play()
}
/// state: UserSettings.getAnimateEmoji
pub fn get_animate_emoji() -> bool {
    state::user_settings().get_animate_emoji()
}
/// state: UserSettings.getAnimateStickers
pub fn get_animate_stickers() -> u32 {
    state::user_settings().get_animate_stickers()
}
/// state: InputKeybind.getByAction(action).combo
pub fn combo_of_action(_action: &str) -> Option<KeyCombo> {
    None
}
/// state: KeyboardUtils.isKeyboardActivationKey
pub fn is_keyboard_activation_key(key: &str) -> bool {
    matches!(key, "Enter" | " " | "Space" | "Spacebar")
}
/// state: LocaleUtils.getFormattingLocale
pub fn formatting_locale() -> Str {
    state::user::locale_utils::get_formatting_locale()
}
/// state: DateFormatting.getFormattedDateTime, which follows the chosen clock
pub fn formatted_date_time(at: f64) -> Str {
    state::user::date_formatting::get_formatted_date_time(at)
}
/// ui-base: features/app/hooks/useSaveData.ts, without following a change
pub fn use_save_data() -> bool {
    use_memo((), || {
        let read = |from: &JsValue, name: &str| js_sys::Reflect::get(from, &name.into()).ok();
        read(&dom::window().navigator(), "connection")
            .filter(|connection| connection.is_object())
            .and_then(|connection| read(&connection, "saveData"))
            .is_some_and(|save| save.is_truthy())
    })
}

// ---- messages ----

/// state: MessagingMessages.preloadLatestPage; false when they are there already
pub fn preload_latest_page(_channel: Id, _guild: Option<Id>) -> bool {
    true
}
/// state: MessageCommands.ensureMembersForMessages(MessagingMessages.getCachedMessages(channelId))
pub fn ensure_members_for_cached_channel_messages(_channel: Id) {}

// ---- calls ----

pub type VoiceStates = Rc<[Rc<VoiceState>]>;
/// area-calls: VoiceRuntime.getAllVoiceStatesInGuild, by channel
pub fn voice_states_in_guild(_guild: Id) -> Rc<[(Id, VoiceStates)]> {
    Rc::default()
}
/// area-calls: VoiceRuntime.getAllVoiceStatesInChannel(ME, channelId)
pub fn voice_states_in_dm(_channel: Id) -> VoiceStates {
    Rc::default()
}
/// area-calls: CallState.hasActiveCall
pub fn has_active_call(channel: Id) -> bool {
    slots::ACTIVE_CALL.is_filled() && slots::ACTIVE_CALL.call(channel)
}
/// area-calls: VoiceParticipantSortUtils.createVoiceParticipantSortSnapshot
#[derive(Default)]
pub struct ParticipantSortSnapshot {}
/// area-calls: VoiceParticipantSortUtils.sortVoiceParticipantItemsWithSnapshot
pub fn sort_voice_participants(
    users: Vec<Rc<User>>,
    _snapshot: Ref<ParticipantSortSnapshot>,
    _guild: Option<Id>,
    _channel: Option<Id>,
) -> Vec<Rc<User>> {
    users
}

// ---- context menus ----

/// ui: ContextMenu.contextMenu.target.target, followed while drawing
pub fn context_menu_target() -> Option<web::HtmlElement> {
    ui::state::context_menu::context_menu().current().and_then(|menu| menu.target)
}
/// ui: ContextMenuCommands.openFromEvent; `menu` gets what closes it
pub fn open_context_menu_from_event(e: &MouseEvent, menu: impl Fn(Callback<()>) -> Node + 'static) {
    ui::commands::context_menu_commands::open_from_event(e, menu, Default::default());
}
/// `FluxerButtonContextMenu`, `FavoritesGuildContextMenu`, `GuildFolderContextMenu`: slots are missing.
pub fn fluxer_button_context_menu(on_close: Callback<()>) -> Node {
    slots::FAVORITES_CONTEXT_MENU.call(slots::MenuFor { about: (), on_close })
}
pub fn favorites_guild_context_menu(_on_close: Callback<()>) -> Node {
    Node::Empty
}
pub fn guild_folder_context_menu(folder: &state::user::user_settings::GuildFolder, guilds: &[Rc<Guild>], on_close: Callback<()>) -> Node {
    slots::GUILD_FOLDER_CONTEXT_MENU.call(slots::MenuFor { about: (folder.id, guilds.to_vec()), on_close })
}

/// `AddGuildModalView`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AddGuildView {
    Create,
    Join,
}
/// `slots::OPEN_ADD_GUILD` cannot say yet which page of the window to begin with.
pub fn open_add_guild(_view: Option<AddGuildView>) {
    slots::OPEN_ADD_GUILD.call(());
}
