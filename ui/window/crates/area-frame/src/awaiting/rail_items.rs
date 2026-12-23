// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the rows of the rail and the hooks beside them still wait for.

mod controls;
pub mod dnd;
pub mod drop_geometry;
mod hover;

pub use controls::*;
pub use hover::use_hover;

use base::constants::channel_constants::GUILD_TEXT_BASED_CHANNEL_TYPES;
use base::constants::user_constants::sticker_animation_options::ALWAYS_ANIMATE;
use base::perm::Permissions;
use base::wire::VoiceState;
use base::Id;
use state::{slots, Channel, Guild, User};
use std::cell::RefCell;
use std::rc::Rc;
use ui::keybind_hint::keybind_utils::KeyCombo;
use view::prelude::*;

// ---- navigation ----

/// state: SelectedChannel.selectedChannelIds.get(guildId)
pub fn selected_channel_id(_guild: Id) -> Option<Id> {
    None
}
/// state: SelectedChannel.getValidatedFavoritesChannel
pub fn validated_favorites_channel() -> Option<Id> {
    None
}
/// state: NavigationCommands.selectChannel, without its question before leaving a page.
pub fn select_channel(guild: Id, channel: Option<Id>) {
    router::transition_to(&match channel {
        Some(channel) => format!("/channels/{guild}/{channel}"),
        None => format!("/channels/{guild}"),
    });
}
/// state: NavigationCommands.selectGuild, without looking for the community's first channel.
pub fn select_guild(guild: Id, channel: Option<Id>) {
    select_channel(guild, channel);
}

/// `components/layout/DirectSelectionOrigin.ts`, which the channel lists use too.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DirectSelectionSurface {
    GuildRail,
}
thread_local! {
    static MARKED_SURFACES: RefCell<Vec<DirectSelectionSurface>> = const { RefCell::new(Vec::new()) };
}
pub fn mark_direct_selection(surface: DirectSelectionSurface) {
    MARKED_SURFACES.with_borrow_mut(|marked| {
        if !marked.contains(&surface) {
            marked.push(surface);
        }
    });
}
pub fn peek_direct_selection(surface: DirectSelectionSurface) -> bool {
    MARKED_SURFACES.with_borrow(|marked| marked.contains(&surface))
}
/// For the list, which scrolls to a community chosen elsewhere.
pub fn consume_direct_selection(surface: DirectSelectionSurface) -> bool {
    MARKED_SURFACES.with_borrow_mut(|marked| {
        let before = marked.len();
        marked.retain(|known| *known != surface);
        marked.len() != before
    })
}

// ---- channels, communities, people ----

/// state: Channels.dmChannels
pub fn dm_channels() -> Rc<[Rc<Channel>]> {
    Rc::default()
}
/// state: Channels.getGuildChannels
pub fn guild_channels(_guild: Id) -> Rc<[Rc<Channel>]> {
    Rc::default()
}
/// state: ChannelShared.filterViewableChannels
pub fn is_viewable_channel(channel: &Channel) -> bool {
    GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind)
}
/// state: ThreadGuilds.isActive
pub fn are_threads_active(_guild: Option<Id>) -> bool {
    true
}
/// state: Permission.can(permission, channel)
pub fn can_in_channel(_asked: Permissions, _channel: &Channel) -> bool {
    true
}
/// state: Permission.can(permission, guild)
pub fn can_in_guild(_asked: Permissions, _guild: &Guild) -> bool {
    false
}
/// state: ChannelUtils.getDMDisplayName
pub fn dm_display_name(channel: &Channel) -> Str {
    let names = || {
        let people = channel.recipient_ids.iter().filter_map(|id| state::users().get_user(*id));
        people.map(|user| user.display_name().to_string()).collect::<Vec<_>>().join(", ").into()
    };
    channel.name.clone().filter(|name| !name.is_empty()).unwrap_or_else(names)
}
/// state: NicknameUtils.getNickname
pub fn nickname(user: &User, _guild: Option<Id>, _channel: Option<Id>) -> Str {
    user.display_name()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GuildCounts {
    pub online_count: u32,
    pub member_count: u32,
}
/// state: GuildCount.getCounts
pub fn guild_counts(_guild: Id) -> Option<GuildCounts> {
    None
}
/// state: GuildCount.requestCounts(guildId, {force: false})
pub fn request_guild_counts(_guild: Id) {}
/// state: MemberSidebar.getLiveOnlineCount
pub fn live_online_count(_guild: Id) -> Option<u32> {
    None
}

rx::store!(fn expanded_folders() -> ObsSet<i64> = ObsSet::new(););
/// state: GuildFolderExpanded.isExpanded, which is also kept between two starts.
pub fn is_folder_expanded(folder: i64) -> bool {
    expanded_folders().contains(&folder)
}
/// state: GuildFolderExpanded.toggleExpanded
pub fn toggle_folder_expanded(folder: i64) {
    if !expanded_folders().remove(&folder) {
        expanded_folders().insert(folder);
    }
}

/// state: AvatarUtils.getGuildRailIconURL; empty without an icon.
pub fn guild_rail_icon_url(guild: &Guild, _animated: bool) -> Str {
    media_url("icons", guild.id, guild.icon.as_ref())
}
/// state: AvatarUtils.getGuildBannerURL; empty without a banner.
pub fn guild_banner_url(guild: &Guild, _animated: bool) -> Str {
    media_url("banners", guild.id, guild.banner.as_ref())
}
pub(super) fn media_url(path: &str, id: Id, hash: Option<&Str>) -> Str {
    match hash {
        Some(hash) if !hash.is_empty() => format!("/media/{path}/{id}/{hash}.webp?size=128").into(),
        _ => Str::EMPTY,
    }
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
    0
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
pub fn guild_mute(_guild: Id) -> (bool, Option<f64>) {
    (false, None)
}
/// state: UserGuildSettings.isChannelDirectlyMuted(null, channelId)
pub fn is_dm_directly_muted(_channel: Id) -> bool {
    false
}
/// state: SidebarPreferences.inlineDmsCollapsed
pub fn inline_dms_collapsed() -> bool {
    false
}
/// state: SidebarPreferences.showCollapsedUnreadDmsBadge
pub fn show_collapsed_unread_dms_badge() -> bool {
    true
}
/// state: SidebarPreferences.showIncomingFriendRequestBadge
pub fn show_incoming_friend_request_badge() -> bool {
    true
}
/// ui: SidebarWidth.SIDEBAR_WIDTH_DEFAULT
pub const SIDEBAR_WIDTH_DEFAULT: f64 = 320.0;
/// state: RuntimeConfig.directMessagesDisabled
pub fn direct_messages_disabled() -> bool {
    false
}
/// state: RuntimeConfig.friendsDisabled
pub fn friends_disabled() -> bool {
    false
}
/// state: RuntimeConfig.personalNotesEnabled
pub fn personal_notes_enabled() -> bool {
    true
}
/// state: RuntimeConfig.singleCommunityEnabled
pub fn single_community_enabled() -> bool {
    false
}
/// state: Theme.effectiveTheme === ThemeTypes.LIGHT
pub fn is_light_theme() -> bool {
    false
}
/// state: UserSettings.getGifAutoPlay
pub fn get_gif_auto_play() -> bool {
    true
}
/// state: UserSettings.getAnimateEmoji
pub fn get_animate_emoji() -> bool {
    true
}
/// state: UserSettings.getAnimateStickers
pub fn get_animate_stickers() -> u32 {
    ALWAYS_ANIMATE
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
pub fn formatting_locale() -> &'static str {
    "en-GB"
}
/// state: DateFormatting.getFormattedDateTime, which follows the chosen clock
pub fn formatted_date_time(at: f64) -> String {
    base::time::date_time(at, formatting_locale(), false)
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
pub fn context_menu_target() -> Option<web::Node> {
    None
}
/// ui: ContextMenuCommands.openFromEvent; `menu` gets what closes it
pub fn open_context_menu_from_event(e: &MouseEvent, menu: impl Fn(Callback<()>) -> Node + 'static) {
    let _ = menu;
    e.prevent_default();
    e.stop_propagation();
}
/// `FluxerButtonContextMenu`, `FavoritesGuildContextMenu`, `GuildFolderContextMenu`: slots are missing.
pub fn fluxer_button_context_menu(_on_close: Callback<()>) -> Node {
    Node::Empty
}
pub fn favorites_guild_context_menu(_on_close: Callback<()>) -> Node {
    Node::Empty
}
pub fn guild_folder_context_menu(_folder: &base::wire::GuildFolder, _guilds: &[Rc<Guild>], _on_close: Callback<()>) -> Node {
    Node::Empty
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
