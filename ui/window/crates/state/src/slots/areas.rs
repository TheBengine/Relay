// SPDX-License-Identifier: AGPL-3.0-or-later
// What areas offer each other; keep it sorted by owner.

use crate::user::account_gates::AccountGateResult;
use crate::{Channel, Guild, GuildMember, Message, User};
use base::wire::{self, VoiceState};
use base::{Id, Str};
use std::rc::Rc;
use view::{Callback, Node};

crate::slots! {
    // P1 area-frame
    /// Goes to a channel or a message, past the age and access gates.
    pub OPEN_CHANNEL(OpenChannel);
    /// What a link inside the window does instead of opening the browser.
    pub IN_APP_LINK(InAppLink) -> Option<Callback>;
    /// `handleDeepLinkUrl`: settings and pages of the window.
    pub OPEN_DEEP_LINK(Str);
    pub OPEN_ROLES_PAGE(Id);
    pub SHOW_ACCESS_DENIED(());
    /// `LogoutModal`: "Sign out?"
    pub OPEN_LOGOUT(());
    /// The page inside every layout; `app` draws it inside the router.
    pub WINDOW(()) -> Node;
    /// `showDmActionErrorModal`: why a conversation could not be opened.
    pub DM_ACTION_ERROR(host::http::Error);
    /// `useFluxerDocumentTitle`: puts these before the window's title until the answer is called.
    pub DOCUMENT_TITLE(Vec<Str>) -> Option<Callback>;

    // P2 area-channels
    pub CHANNEL_ICON(ChannelIcon) -> Node;
    pub CHANNEL_MENU(ChannelMenu);
    /// Header and channel list of the community in the address, with the page beside them.
    pub GUILD_LAYOUT(Node) -> Node;
    pub FAVORITES_LAYOUT(Node) -> Node;
    /// "Create or join a community".
    pub OPEN_ADD_GUILD(());
    pub GUILD_CONTEXT_MENU(MenuFor<Rc<Guild>>) -> Node;
    /// Lists of invites are drawn from these.
    pub INVITE_LIST_PART(InviteListPart) -> Node;
    /// The communities this person can be invited to, by name.
    pub INVITABLE_COMMUNITIES(Id) -> Vec<InvitableCommunity>;
    /// Makes an invite and sends it to them.
    pub INVITE_TO_COMMUNITY((Id, InvitableCommunity));
    pub FAVORITES_CONTEXT_MENU(MenuFor<()>) -> Node;
    /// `InviteModal` of a channel.
    pub OPEN_INVITE(Id);

    // P3 area-people
    /// Direct messages and friends, with the page beside them; empty: the friends page.
    pub DM_LAYOUT(Node) -> Node;
    pub GUILD_MEMBERS_PAGE(Id) -> Node;
    /// The members beside this channel, a community's or a group's.
    pub CHANNEL_MEMBERS(Id) -> Node;
    /// The menu of a person (first) in a group (second).
    pub GROUP_DM_MEMBER_CONTEXT_MENU(MenuFor<(Id, Id)>) -> Node;
    pub DM_CONTEXT_MENU(MenuFor<(Rc<Channel>, Option<Rc<User>>)>) -> Node;
    pub GROUP_DM_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;
    pub GROUP_DM_AVATAR(GroupAvatar) -> Node;
    pub EDIT_GROUP(Id);
    pub ADD_FRIENDS_TO_GROUP(Id);
    /// The group and the person whose name in it changes.
    pub CHANGE_GROUP_NICKNAME((Id, Id));
    /// Asks first.
    pub LEAVE_GROUP(Id);

    // P4 area-messages
    /// The channel in the address, or the message in it, or the thread beside it.
    pub CHANNEL_PAGE(()) -> Node;
    pub CHANNEL_HEADER(ChannelHeader) -> Node;
    /// Instead of the page of a community with mature content nobody has agreed to yet.
    pub MATURE_CONTENT_GATE(Id) -> Node;
    /// Who writes in a channel now, without oneself and those one has blocked. Followed while drawing.
    pub TYPING_USERS(Id) -> Vec<Rc<User>>;
    /// "Anna is typing...", with the names as the message list writes them.
    pub TYPING_TEXT((Id, Vec<Rc<User>>)) -> Node;
    /// The threads under a channel in the channel list.
    pub SIDEBAR_THREADS(SidebarThreads) -> Node;
    /// Activity and mentions in the threads under a channel.
    pub SIDEBAR_THREAD_ACTIVITY(Id) -> (bool, bool);

    // P5 area-media
    /// `MessageAttachments`: everything of a message below its text.
    pub MESSAGE_ATTACHMENTS(MessageAttachments) -> Node;

    // P6 area-actions
    /// `MessageReactions`: the row of reactions below a message.
    pub MESSAGE_REACTIONS(MessageReactionsShown) -> Node;
    /// `MessageThreadChip`: the thread that hangs on a message.
    pub MESSAGE_THREAD_CHIP(Rc<Message>) -> Node;
    /// `MessageContextMenu`, with the items of the picture, sticker or emoji that was clicked.
    pub MESSAGE_MENU(MessageMenu) -> Node;
    /// `ExternalLinkWarningModal`
    pub WARN_OF_LINK(Str);

    // P7 area-composer
    /// `MessageUploadProgress`: instead of the files of a message that is on its way.
    pub MESSAGE_UPLOAD_PROGRESS(MessageUpload) -> Node;

    // P8 area-pickers
    /// `ExpressionInfoPopout` around a sticker in a message.
    pub STICKER_POPOUT(StickerPopout) -> Node;
    /// `StickerInlineMenuItems`
    pub STICKER_MENU_ITEMS(MenuFor<base::wire::MessageSticker>) -> Node;
    /// Whether a picture or GIF is among the favorites; followed while drawing.
    pub MEDIA_IS_FAVORITE(MediaFavorite) -> bool;
    /// Takes it out, or asks for a name and puts it in.
    pub TOGGLE_MEDIA_FAVORITE(MediaFavorite);
    pub EMOJI_POPOUT(EmojiPopout) -> Node;
    pub EMOJI_MENU(EmojiMenu);

    // P9 area-search
    pub OPEN_QUICK_SWITCHER(());

    // P10 area-profiles
    pub USER_POPOUT(UserPopout) -> Node;
    /// The same beside the member list, where it slides the other way.
    pub MEMBER_POPOUT(MemberPopout) -> Node;
    pub GUILD_MEMBER_CONTEXT_MENU(MenuFor<MemberShown>) -> Node;
    pub VOICE_ACTIVITY_CARD(VoiceActivity) -> Node;
    pub USER_AREA_POPOUT(()) -> Node;
    pub CUSTOM_STATUS(CustomStatusShown) -> Node;
    /// `/users/<id>`: opens the profile over the page before it.
    pub OPEN_LINKED_PROFILE(Id);
    /// `RelationshipActionUtils`; all but a request ask first.
    pub CHANGE_RELATIONSHIP(ChangeRelationship);
    pub CHANGE_FRIEND_NICKNAME(Id);
    /// A line about a person that several menus have.
    pub USER_CONTEXT_MENU(MenuFor<Rc<User>>) -> Node;
    pub USER_MENU_ITEM(UserMenuItem) -> Node;

    // P11 area-settings
    /// The tab, or the one open last.
    pub OPEN_USER_SETTINGS(Option<&'static str>);
    /// The tab and the part of it to begin with, such as `("my_profile", "profile-badges")`.
    pub OPEN_USER_SETTINGS_SECTION((&'static str, Str));
    /// `ComponentBus` `USER_SETTINGS_TAB_SELECT`: another tab in the settings window that is open.
    pub SELECT_USER_SETTINGS_TAB((&'static str, Option<Str>));
    pub SETTINGS_CONTEXT_MENU(MenuFor<()>) -> Node;
    /// `AccountGateSlate`: what the account needs before it can do this.
    pub ACCOUNT_GATE(AccountGateResult) -> Node;
    /// `AssetSourceModal` and `AssetCropModal`, with what they say about files that cannot be used.
    pub CHOOSE_IMAGE(ChooseImage);

    // P12 area-preferences
    pub QUICK_CSS_EDITOR(()) -> Node;
    /// `RecordDebugModal`, in developer mode.
    pub RECORD_DEBUG(RecordDebug);
    pub NEKO(()) -> Node;

    // P13 area-community
    /// `MatureMediaGateDetailsModal`: why a picture is not shown.
    pub OPEN_MATURE_MEDIA_GATE_DETAILS(());
    pub SELF_ASSIGNABLE_ROLES_PAGE(Id) -> Node;
    /// `GuildSettingsModal`, at a tab.
    pub OPEN_GUILD_SETTINGS((Id, Option<&'static str>));
    /// `ChannelSettingsModal`, at a tab; also of a category.
    pub OPEN_CHANNEL_SETTINGS((Id, Option<&'static str>));

    // P14 area-calls
    /// "Voice connected" above the user area.
    pub VOICE_CONNECTION_STATUS(()) -> Node;
    pub VOICE_AUDIO_SETTINGS_MENU(MenuFor<()>) -> Node;
    /// What the call keeps doing whatever page is open: sounds, reconnecting, incoming calls.
    pub CALL_OVERLAYS(()) -> Node;
    pub TOGGLE_SELF_MUTE(());
    pub TOGGLE_SELF_DEAFEN(());
    /// Followed while drawing, like any store.
    pub OWN_AUDIO(()) -> OwnAudio;
    pub VOICE_CONNECTION(()) -> VoiceConnection;
    /// Does the call fill the whole window?
    pub CALL_FULLSCREEN(()) -> bool;
    pub ACTIVE_CALL(Id) -> bool;
    /// Is this person in the call of this conversation?
    pub CALL_PARTICIPANT((Id, Id)) -> bool;
    /// Rings, in a direct conversation or a group.
    pub START_CALL(Id);
    pub JOIN_VOICE(JoinVoice);
    /// How many are in a voice channel. Followed while drawing.
    pub VOICE_USER_COUNT(VoiceChannel) -> u32;
    /// Below a voice channel in the channel list.
    pub VOICE_PARTICIPANTS(VoiceChannel) -> Node;
    /// Below a closed category: who is in its voice channels.
    pub COLLAPSED_VOICE_PARTICIPANTS((Id, Vec<Id>)) -> Node;
    /// The same below the one channel one is in.
    pub COLLAPSED_VOICE_AVATARS(VoiceChannel) -> Node;
    /// Makes the call small, so that the messages below it show.
    pub SHOW_CHAT_OF_CALL(Id);
    /// Is everything said in this channel encrypted from end to end? Only of the one connected to.
    pub CALL_ENCRYPTED(Id) -> bool;

    // P16 area-relay
    /// What stands on `/login`, with its own card, title bar and background.
    pub START_PAGE(()) -> Node;
    /// Rows above the window that say which community cannot be reached.
    pub RELAY_CONNECTION_BAR(()) -> Node;
    pub RELAY_CONNECTION_ROWS(()) -> usize;
    /// Stands in the middle of a community that shows no channels because Relay is not connected to it.
    pub RELAY_GUILD_NOTICE(Id) -> Option<RelayGuildNotice>;
    /// "Group invitations" under Friends, nothing without any; the props draw the row around it.
    pub RELAY_GROUP_INVITATIONS_ROW(RelayRow) -> Node;
    /// Bars above the composer: a waiting message, the choice about encryption.
    pub RELAY_COMPOSER_NOTICES((Id, Option<Id>)) -> Node;
    /// Beside a message's time, when it was not protected the usual way.
    pub RELAY_PROTECTION_MARK(Rc<Message>) -> Node;
    /// Instead of the text that cannot be decrypted; `true`: inside a line.
    pub RELAY_UNAVAILABLE_BODY((Rc<Message>, bool)) -> Node;
    /// The lock before a community's name, and its size.
    pub RELAY_KIND_MARK((Id, u32)) -> Node;
    /// The same in words; with the space below it in pixels.
    pub RELAY_KIND_NOTICE((Id, u32)) -> Node;
    /// "Check access", at the end of a channel's permissions.
    /// The Sounds part of Voice & video, with the name the menu scrolls to.
    pub RELAY_SOUNDS_SECTION(Str) -> Node;
    pub RELAY_ACCESS_CHECK(Id) -> Node;
    /// A page of a community's settings that only Relay has, by the tab's name (`relay_hosting`, `relay_reports`...).
    pub RELAY_GUILD_SETTINGS_TAB((&'static str, Id)) -> Node;
    /// A dialog that the core drives, by kind: `join`, `invite`, `host_setup`, `handover`, `relay_account`, `sign_in`...
    pub OPEN_RELAY_FLOW((&'static str, serde_json::Map<String, serde_json::Value>));
    /// Compare security codes with one person.
    pub OPEN_RELAY_VERIFY(RelayVerify);
    /// Named whisper groups, with this person's choices first.
    pub OPEN_RELAY_SQUADS(Option<Id>);
    /// "Set up your sound", before the first call; told when it is over, also when it was skipped.
    pub OPEN_RELAY_SOUND_SETUP(Callback<()>);
    /// Once, after the first page is shown.
    pub START_RELAY(());
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VoiceChannel {
    pub guild: Id,
    pub channel: Id,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JoinVoice {
    pub guild: Id,
    pub channel: Id,
    /// Leaves another call without asking.
    pub skip_confirm: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SidebarThreads {
    pub guild: Id,
    pub parent: Id,
    pub collapsed: bool,
}
/// A context menu about something; `on_close` closes it.
#[derive(Clone)]
pub struct MenuFor<T> {
    pub about: T,
    pub on_close: view::Callback<()>,
}
#[derive(Clone)]
pub struct GroupAvatar {
    pub channel: Rc<Channel>,
    pub size: u32,
}
#[derive(Clone)]
pub struct CustomStatusShown {
    pub user: Id,
    pub class_name: Option<&'static str>,
    pub show_tooltip: bool,
    pub constrained: bool,
    pub animate_on_parent_hover: bool,
}
#[derive(Clone)]
pub struct MessageAttachments {
    pub message: Rc<Message>,
    pub channel: Option<Rc<Channel>>,
    /// `true`: without asking first.
    pub handle_delete: Option<Callback<bool>>,
    pub on_popout_toggle: Option<Callback<bool>>,
    /// Shown somewhere else than in its channel: pins, search, a question before deleting.
    pub is_preview: bool,
    pub suppress_message_actions: bool,
}
#[derive(Clone)]
pub struct MessageReactionsShown {
    pub message: Rc<Message>,
    pub is_preview: bool,
    pub on_popout_toggle: Option<Callback<bool>>,
}
#[derive(Clone)]
pub struct MessageUpload {
    pub message: Rc<Message>,
    pub attachment: base::wire::Attachment,
}
#[derive(Clone)]
pub struct MessageMenu {
    pub message: Rc<Message>,
    pub source_channel: Option<Rc<Channel>>,
    /// `true`: without asking first.
    pub on_delete: Option<Callback<bool>>,
    pub on_close: Callback<()>,
    /// `inlineMediaItems`: copying and downloading, in a group of their own near the top.
    pub inline_media_items: Option<Node>,
    /// `inlineStickerOrEmojiItems`: groups of the sticker or emoji.
    pub inline_sticker_items: Option<Node>,
    /// `mediaGroups` with `attachmentExtraContent`: what stands in the submenu about the file.
    pub media_submenu: Option<Node>,
}
#[derive(Clone)]
pub struct StickerPopout {
    pub sticker: base::wire::MessageSticker,
    pub preview_url: Str,
    pub child: Node,
}
/// A picture, recording or GIF of a message (`useMediaFavorite`).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct MediaFavorite {
    pub channel_id: Option<Id>,
    pub message_id: Option<Id>,
    pub attachment_id: Option<Id>,
    pub embed_index: Option<usize>,
    pub default_name: Str,
    pub default_alt_text: Option<Str>,
    pub content_hash: Option<Str>,
    /// A GIF, known by its address: kept without its bytes.
    pub gif: Option<FavoriteGifMedia>,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct FavoriteGifMedia {
    pub url: Str,
    pub proxy_url: Str,
    pub width: f64,
    pub height: f64,
}
/// Own microphone and speaker as the user area shows them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct OwnAudio {
    pub muted: bool,
    pub deafened: bool,
    pub guild_muted: bool,
    pub guild_deafened: bool,
    pub permission_muted: bool,
    pub mute_reason: Option<MuteReason>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MuteReason {
    Guild,
    PushToTalk,
    Permission,
    SelfMuted,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct VoiceConnection {
    pub connected: bool,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
}

#[derive(Clone)]
pub struct RelayGuildNotice {
    pub title: Str,
    pub body: Str,
    /// Given when a new sign-in opens the community again.
    pub action: Option<Node>,
}
/// Draws a row of the list of direct messages around what it is given, with what a click does.
#[derive(Clone)]
pub struct RelayRow {
    pub item: view::Callback<(view::Callback<()>, Node), Node>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RelayVerify {
    pub user: Id,
    /// Which community, when the person is in several.
    pub guild: Option<Id>,
}
/// Where a link or a mention in a message leads.
#[derive(Clone, PartialEq)]
pub struct OpenChannel {
    pub channel: Id,
    pub message: Option<Id>,
    /// The message and channel the way back leads to.
    pub back: (Option<Id>, Option<Id>),
    /// Opened from a mention: Shift or Ctrl may open a thread beside (`openThreadFromEvent`).
    pub mention: bool,
    pub shift: bool,
}
/// `getInAppLinkAction`
#[derive(Clone, PartialEq)]
pub struct InAppLink {
    pub url: Str,
    pub guild: Option<Id>,
    pub back: (Option<Id>, Option<Id>),
}
#[derive(Clone, PartialEq)]
pub struct ChannelIcon {
    /// `None`: a channel nobody knows, only its kind counts.
    pub channel: Option<Id>,
    /// `ChannelTypes`
    pub kind: u32,
    pub class_name: Str,
    pub data_flx: Str,
    /// `1rem` for the source's `sm`; `None`: as large as its class makes it.
    pub size: Option<Str>,
}
#[derive(Clone)]
pub struct ChannelMenu {
    pub channel: Id,
    pub event: web_sys::MouseEvent,
    /// Told `true` when it opens and `false` when it is gone.
    pub opened: Callback<bool>,
}
/// `ExpressionInfoPopout` around an emoji in a message.
#[derive(Clone)]
pub struct EmojiPopout {
    pub emoji: Option<Str>,
    pub guild: Option<Id>,
    pub name: Str,
    pub label: Str,
    pub preview_url: Option<Str>,
    pub child: Node,
}
#[derive(Clone)]
pub struct EmojiMenu {
    pub emoji: Str,
    pub name: Str,
    pub animated: bool,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub message: Option<Id>,
    pub event: web_sys::MouseEvent,
}
/// The bar above a page that is no channel.
#[derive(Clone)]
pub struct ChannelHeader {
    pub left_content: Node,
    pub show_members_toggle: bool,
    pub show_pins: bool,
}
/// Somebody of a community, where a list shows them.
#[derive(Clone)]
pub struct MemberShown {
    pub user: Rc<User>,
    pub guild: Id,
    pub channel: Option<Id>,
    pub member: Option<Rc<GuildMember>>,
}
/// `PreloadableUserPopout` without its own context menu and without a backdrop.
#[derive(Clone)]
pub struct MemberPopout {
    pub user: Rc<User>,
    pub guild: Option<Id>,
    pub member: Option<Rc<GuildMember>>,
    pub channel: Id,
    pub child: Node,
}
/// `UserVoiceActivity`
#[derive(Clone, PartialEq)]
pub struct VoiceActivity {
    pub voice_state: Rc<VoiceState>,
    pub connection: Str,
    pub guild: Option<Id>,
    pub channel: Id,
    pub is_streaming: bool,
    pub stream_key: Option<Str>,
    pub participants: Vec<Id>,
    pub participant_users: Vec<Rc<User>>,
}
/// `PreloadableUserPopout` around whatever stands for the person.
#[derive(Clone)]
pub struct UserPopout {
    pub user: Id,
    pub guild: Option<Id>,
    pub position: &'static str,
    pub child: Node,
}
#[derive(Clone)]
pub enum InviteListPart {
    /// `InviteDateToggle`
    DateToggle { show_created: bool, on_toggle: Callback<bool> },
    /// `InviteListHeader`
    Header { show_created: bool },
    /// `InviteListItem`
    Item { invite: Rc<wire::Invite>, show_created: bool, on_revoke: Callback<Str> },
}
#[derive(Clone, PartialEq, Debug)]
pub struct InvitableCommunity {
    pub guild: Id,
    pub name: Str,
    /// The channel an invite is made for.
    pub channel: Id,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelationshipChange {
    SendRequest,
    AcceptRequest,
    RemoveFriend,
    Block,
    Unblock,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChangeRelationship {
    pub user: Id,
    pub change: RelationshipChange,
    /// Shift was held: it is not asked (`shouldBypassRelationshipConfirmation`).
    pub bypass_confirm: bool,
}
/// `UserMenuItems`, `RelationshipMenuItems` and `VoiceParticipantMenuItems`, each by its name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UserMenuItemKind {
    UserProfile,
    MentionUser,
    MessageUser,
    StartVoiceCall,
    StartVideoCall,
    RemoveFriend,
    AddNote,
    ChangeFriendNickname,
    InviteToCommunity,
    RelationshipAction,
    BlockUser,
    UnblockUser,
    DebugUser,
    ParticipantVolumeSlider,
    LocalMuteParticipant,
    EntranceSoundListener,
}
#[derive(Clone)]
pub struct UserMenuItem {
    pub kind: UserMenuItemKind,
    pub user: Rc<User>,
    pub guild: Option<Id>,
    pub on_close: view::Callback<()>,
}
#[derive(Clone)]
pub struct ChooseImage {
    /// `guild_icon`, `avatar`, `banner`...: which files are taken (`AssetFormatPolicy`).
    pub policy: &'static str,
    /// `AssetType`: how it is cut.
    pub crop: &'static str,
    pub title: Str,
    pub animated: bool,
    /// The picture as a `data:` address.
    pub on_done: Callback<Str>,
}
#[derive(Clone)]
pub struct RecordDebug {
    pub label: Str,
    pub title: Str,
    pub record: serde_json::Value,
}
