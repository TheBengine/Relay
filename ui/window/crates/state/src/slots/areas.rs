// SPDX-License-Identifier: AGPL-3.0-or-later
// What areas offer each other; keep it sorted by owner.

use crate::{Channel, Guild, Message, User};
use base::{Id, Str};
use std::rc::Rc;
use view::{Callback, ElementRef, Node, Ref};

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
    /// The page inside every layout; `app` draws it inside the router.
    pub WINDOW(()) -> Node;
    /// `useFluxerDocumentTitle`, a hook: the parts of the title while the page that calls it is there.
    pub USE_DOCUMENT_TITLE(Vec<Str>);

    // P2 area-channels
    pub CHANNEL_ICON(ChannelIcon) -> Node;
    pub CHANNEL_MENU(ChannelMenu);
    /// Header and channel list of the community in the address, with the page beside them.
    pub GUILD_LAYOUT(Node) -> Node;
    pub FAVORITES_LAYOUT(Node) -> Node;
    /// "Create or join a community".
    pub OPEN_ADD_GUILD(());
    pub GUILD_CONTEXT_MENU(MenuFor<Rc<Guild>>) -> Node;
    /// The bell in a channel's header.
    pub CHANNEL_NOTIFICATION_BUTTON(Rc<Channel>) -> Node;
    pub CHANNEL_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;

    // P3 area-people
    /// Direct messages and friends, with the page beside them; empty: the friends page.
    pub DM_LAYOUT(Node) -> Node;
    pub GUILD_MEMBERS_PAGE(Id) -> Node;
    pub DM_CONTEXT_MENU(MenuFor<(Rc<Channel>, Option<Rc<User>>)>) -> Node;
    pub GROUP_DM_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;
    pub GROUP_DM_AVATAR(GroupAvatar) -> Node;
    /// Above the first message with a person, in a group, and in the notes to oneself.
    pub DM_WELCOME_SECTION((Id, Rc<Channel>)) -> Node;
    pub GROUP_DM_WELCOME_SECTION(Rc<Channel>) -> Node;
    pub PERSONAL_NOTES_WELCOME_SECTION(Id) -> Node;
    /// `DMChannelView`: a direct message or a group, with its header.
    pub DM_CHANNEL_VIEW(Id) -> Node;
    /// `ChannelMembers`, the list beside the messages.
    pub CHANNEL_MEMBERS((Rc<Channel>, Rc<Guild>)) -> Node;
    /// "Create group DM" with the people of this channel chosen.
    pub OPEN_CREATE_GROUP_DM(Rc<Channel>);
    pub OPEN_EDIT_GROUP(Id);

    // P4 area-messages
    /// The channel in the address, or the message in it, or the thread beside it.
    pub CHANNEL_PAGE(()) -> Node;
    /// `SystemMessageUtils.stringify`: "Alex pinned a message to this channel"; nothing for a message somebody wrote.
    pub SYSTEM_MESSAGE_TEXT(Rc<Message>) -> Option<Str>;
    /// The bar above every page: name and buttons of a channel, or `left` on pages that are none.
    pub CHANNEL_HEADER(ChannelHeader) -> Node;
    /// What stands in place of the composer; the typing people of `channel` above it.
    pub CHANNEL_BARRIER(Barrier) -> Node;
    /// `openChannelFollowModal`; Relay's servers cannot copy announcements yet.
    pub OPEN_CHANNEL_FOLLOW(Id);

    // P5 area-media
    /// Files, embeds, forwarded messages, stickers and reactions below a message's text.
    pub MESSAGE_ATTACHMENTS(MessageParts) -> Node;
    pub MESSAGE_POLL(Rc<Message>) -> Node;
    /// The line "the poll ended", with its result.
    pub POLL_RESULT_MESSAGE(Rc<Message>) -> Node;

    // P6 area-actions
    pub CHANNEL_PINS_BUTTON(Rc<Channel>) -> Node;
    pub THREADS_BUTTON(Rc<Channel>) -> Node;
    pub THREAD_NOTIFICATION_BUTTON(Rc<Channel>) -> Node;
    pub THREAD_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;
    /// `ThreadParentCrumb` before a thread's name; the class of its icon.
    pub THREAD_PARENT_CRUMB((Rc<Channel>, &'static str)) -> Node;
    /// `ThreadSplitView`: the page of a channel with the thread that is open beside it.
    pub THREAD_SPLIT_VIEW((Rc<Channel>, Node)) -> Node;
    pub THREAD_COMPOSER(Rc<Channel>) -> Node;
    pub FORUM_CHANNEL(Rc<Channel>) -> Node;
    pub JUMP_TO_ORIGINAL_POST_BUTTON(Rc<Channel>) -> Node;
    /// What the inbox button opens.
    pub INBOX_POPOUT(()) -> Node;
    pub MESSAGE_ACTION_BAR(MessageActionBar) -> Node;
    pub MESSAGE_CONTEXT_MENU(MessageMenu) -> Node;
    pub MESSAGE_REACTIONS(Rc<Message>) -> Node;
    /// `getMessagePermissions`, the part a double click on a message asks for.
    pub MESSAGE_PERMISSIONS((Rc<Message>, Rc<Channel>)) -> Option<MessagePermissions>;
    /// "started a thread" and the first line in a thread, by the message's kind.
    pub THREAD_SYSTEM_MESSAGE(Rc<Message>) -> Node;
    /// Below the message a thread began with.
    pub THREAD_STARTER_DIVIDER(Rc<Message>) -> Node;
    /// Below the first message of a post in a forum.
    pub FORUM_POST_ACTIONS(Rc<Channel>) -> Node;
    /// `ExternalLinkWarningModal`
    pub WARN_OF_LINK(Str);
    /// Above the first message of a thread.
    pub THREAD_WELCOME_SECTION(Rc<Channel>) -> Node;

    // P7 area-composer
    /// Takes files dropped on or pasted into the messages of a channel.
    pub UPLOAD_MANAGER(UploadManager) -> Node;
    /// `usePresentableTypingUsers`: who is writing in a channel, as far as they are known. Followed while drawing.
    pub PRESENTABLE_TYPING_USERS(Id) -> Vec<Rc<User>>;
    /// `ChannelTextarea`; `true`: a call covers it.
    pub CHANNEL_TEXTAREA((Rc<Channel>, bool)) -> Node;
    /// `TypingUsers`, told in what it may overflow.
    pub TYPING_USERS((Rc<Channel>, ElementRef)) -> Node;
    pub TYPING_ANNOUNCER(Rc<Channel>) -> Node;
    /// Instead of a message's text while it is edited.
    pub EDITING_MESSAGE_INPUT(EditingMessageInput) -> Node;

    // P8 area-pickers
    /// `checkEmojiAvailability`: given when this custom emoji cannot be used in the channel, with why if that is known.
    pub EMOJI_LOCK((Id, Rc<Channel>)) -> Option<Option<Str>>;
    pub EMOJI_POPOUT(EmojiPopout) -> Node;
    pub EMOJI_MENU(EmojiMenu);

    // P9 area-search
    pub OPEN_QUICK_SWITCHER(());
    /// The search field in the header with its text, and what it finds.
    pub MESSAGE_SEARCH_BAR(MessageSearchBar) -> Node;
    pub CHANNEL_SEARCH_RESULTS(Rc<Channel>) -> Node;
    /// `useChannelSearchState`, followed while drawing.
    pub CHANNEL_SEARCH(Option<Rc<Channel>>) -> ChannelSearch;
    /// `setIsSearchActive(false)`
    pub HIDE_CHANNEL_SEARCH(Rc<Channel>);

    // P10 area-profiles
    pub USER_POPOUT(UserPopout) -> Node;
    /// `PreloadableUserPopout` around a message's name or avatar, with the menu of a right click.
    pub AUTHOR_POPOUT(AuthorPopout) -> Node;
    pub USER_AREA_POPOUT(()) -> Node;
    pub CUSTOM_STATUS(CustomStatusShown) -> Node;
    /// `/users/<id>`: opens the profile over the page before it.
    pub OPEN_LINKED_PROFILE(Id);
    pub OPEN_ADD_FRIENDS_TO_GROUP(Id);
    /// `unblockUser`, which says so when it fails.
    pub UNBLOCK_USER(Id);

    // P11 area-settings
    /// The tab, or the one open last.
    pub OPEN_USER_SETTINGS(Option<&'static str>);
    pub SETTINGS_CONTEXT_MENU(MenuFor<()>) -> Node;

    // P12 area-preferences
    pub QUICK_CSS_EDITOR(()) -> Node;
    pub NEKO(()) -> Node;

    // P13 area-community
    pub SELF_ASSIGNABLE_ROLES_PAGE(Id) -> Node;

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
    /// `VoiceRuntime.noteChannelContentRendered`: messages are on the screen; what a call loads may begin.
    pub CHANNEL_CONTENT_RENDERED(());
    /// Voice and video call in the header of a direct message.
    pub CALL_BUTTONS(Rc<Channel>) -> Node;
    /// What a voice or stage channel needs to know of its call, a hook. Called for every channel of a community.
    pub USE_CHANNEL_CALL(Rc<Channel>) -> ChannelCall;
    /// `ChannelCompactCallSurface`
    pub COMPACT_CALL_SURFACE(CompactCallSurface) -> Node;
    /// `VoiceCallView` over the whole page.
    pub VOICE_CALL_VIEW(VoiceCallView) -> Node;
    /// `CompactVoiceCallStreamHeaderInfo`; told when something it opens is open.
    pub CALL_STREAM_INFO((Rc<Channel>, Callback<bool>)) -> Node;
    /// "The call is in its own window"
    pub POPPED_OUT_BAR(Rc<Channel>) -> Node;
    pub VOICE_E2EE_INDICATOR(Rc<Channel>) -> Node;
    pub STAGE_HEADER(Rc<Channel>) -> Node;
    /// `StageView` before joining.
    pub STAGE_PREJOIN(StagePrejoin) -> Node;
    /// The panel of a stage that is open, if any; `true`: its chat in any case.
    pub STAGE_SIDE_PANEL((Rc<Channel>, bool)) -> Node;
    pub OPEN_STAGE_CHAT(Id);
    /// `StageChannels.watchStage`; the answer ends it.
    pub WATCH_STAGE((Id, Id)) -> Option<Callback>;
    /// Joins the call that goes on in this private channel; `None` when there is none, or this person is in it.
    pub JOINABLE_CALL(Id) -> Option<Callback<()>>;
    /// "started the stage" and what else happens on a stage.
    pub STAGE_SYSTEM_MESSAGE(Rc<Message>) -> Node;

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

/// A context menu about something; `on_close` closes it.
#[derive(Clone)]
pub struct MenuFor<T> {
    pub about: T,
    pub on_close: view::Callback<()>,
}
#[derive(Clone)]
pub struct UploadManager {
    pub channel: Rc<Channel>,
    pub can_attach_files: bool,
    pub can_send_messages: bool,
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
/// `PreloadableUserPopout` around whatever stands for the person.
#[derive(Clone)]
pub struct UserPopout {
    pub user: Id,
    pub guild: Option<Id>,
    pub position: &'static str,
    pub child: Node,
}
/// `ChannelHeader`. What it is told of the search comes from `CHANNEL_SEARCH`.
#[derive(Clone, Default)]
pub struct ChannelHeader {
    pub channel: Option<Rc<Channel>>,
    /// Instead of the channel's name.
    pub left: Node,
    pub voice_call_supplement: Node,
    pub show_members_toggle: bool,
    pub hide_pins: bool,
    pub force_voice_call_style: bool,
    pub member_list_default_hidden: bool,
    /// Told `true` while something of the header is open.
    pub on_chrome_pin: Option<Callback<bool>>,
}
#[derive(Clone, PartialEq)]
pub enum BarrierKind {
    /// Milliseconds that remain.
    AccountTooNew(f64),
    NotMemberLongEnough(f64),
    AccountLimited,
    SendMessageDisabled,
    TimedOut(f64),
    AnnouncementFollow,
    Default,
    SystemDm,
    BlockedUser { user: Id, name: Str },
}
#[derive(Clone)]
pub struct Barrier {
    pub kind: BarrierKind,
    pub channel: Option<Rc<Channel>>,
}
#[derive(Clone)]
pub struct MessageSearchBar {
    pub channel: Rc<Channel>,
    pub high_contrast: bool,
    /// The bar puts here what gives it the focus.
    pub focus: Ref<Option<Callback>>,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ChannelSearch {
    pub query: Str,
    pub is_active: bool,
}
/// The call of a voice or stage channel as its page sees it.
#[derive(Clone, PartialEq, Default)]
pub struct ChannelCall {
    /// This computer is in it.
    pub connected: bool,
    /// It has its own window, and this person may read here.
    pub popped_out: bool,
    /// It fills the page; counts the wishes for full screen.
    pub fullscreen: Option<u32>,
    pub joining: bool,
    /// The call hides the chat, as chosen last.
    pub expanded: bool,
    pub commands: Option<ChannelCallCommands>,
}
#[derive(Clone, PartialEq)]
pub struct ChannelCallCommands {
    pub join: Callback,
    pub open_fullscreen: Callback,
    pub close_fullscreen: Callback,
    pub set_expanded: Callback<bool>,
}
#[derive(Clone)]
pub struct CompactCallSurface {
    pub channel: Rc<Channel>,
    pub expanded: bool,
    pub unread_count: u32,
    /// Otherwise a placeholder without control bar, `fallback` filling it, audio only.
    pub live: bool,
    pub fallback: Node,
    pub reserve_header_chrome: bool,
    pub on_toggle_expanded: Callback,
    pub on_fullscreen: Option<Callback>,
}
#[derive(Clone)]
pub struct VoiceCallView {
    pub channel: Rc<Channel>,
    pub fullscreen_request: u32,
    pub on_close: Callback,
}
#[derive(Clone)]
pub struct StagePrejoin {
    pub channel: Rc<Channel>,
    pub on_join: Callback,
    pub submitting: bool,
}
/// What `MessageAttachments` reads from `MessageViewContext`.
#[derive(Clone)]
pub struct MessageParts {
    pub channel: Rc<Channel>,
    pub message: Rc<Message>,
    pub is_hovering: bool,
    pub message_display_compact: bool,
    /// In the settings or in a list, and then whether it is the list.
    pub preview: Option<PreviewPlace>,
    pub suppress_message_actions: bool,
    /// `true`: without asking.
    pub handle_delete: Callback<bool>,
    pub on_popout_toggle: Option<Callback<bool>>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PreviewPlace {
    Settings,
    ListPopout,
}
#[derive(Clone)]
pub struct MessageActionBar {
    pub message: Rc<Message>,
    pub channel: Rc<Channel>,
    pub is_active: bool,
    /// `true`: without asking.
    pub handle_delete: Callback<bool>,
    pub on_popout_toggle: Callback<bool>,
}
#[derive(Clone)]
pub struct MessageMenu {
    pub message: Rc<Message>,
    pub channel: Rc<Channel>,
    /// The link, emoji or sticker under the mouse.
    pub link_url: Option<Str>,
    pub on_delete: Callback<bool>,
    pub on_close: Callback<()>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MessagePermissions {
    pub can_send_messages: bool,
    pub can_edit_message: bool,
}
#[derive(Clone)]
pub struct EditingMessageInput {
    pub channel: Rc<Channel>,
    pub message: Rc<Message>,
    pub on_cancel: Callback<()>,
    pub on_submit: Callback<Str>,
}
#[derive(Clone)]
pub struct AuthorPopout {
    pub user: Rc<User>,
    pub webhook: Option<Id>,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub message: Option<Rc<Message>>,
    /// Told `true` when it opens and `false` when it closes.
    pub on_toggle: Option<Callback<bool>>,
    pub child: Node,
}
