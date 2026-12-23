// SPDX-License-Identifier: AGPL-3.0-or-later
// What areas offer each other; keep it sorted by owner.

use crate::{Channel, Guild, Message, User};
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
    /// The page inside every layout; `app` draws it inside the router.
    pub WINDOW(()) -> Node;

    // P2 area-channels
    pub CHANNEL_ICON(ChannelIcon) -> Node;
    pub CHANNEL_MENU(ChannelMenu);
    /// Header and channel list of the community in the address, with the page beside them.
    pub GUILD_LAYOUT(Node) -> Node;
    pub FAVORITES_LAYOUT(Node) -> Node;
    /// "Create or join a community".
    pub OPEN_ADD_GUILD(());
    pub GUILD_CONTEXT_MENU(MenuFor<Rc<Guild>>) -> Node;

    // P3 area-people
    /// Direct messages and friends, with the page beside them; empty: the friends page.
    pub DM_LAYOUT(Node) -> Node;
    pub GUILD_MEMBERS_PAGE(Id) -> Node;
    pub DM_CONTEXT_MENU(MenuFor<(Rc<Channel>, Option<Rc<User>>)>) -> Node;
    pub GROUP_DM_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;
    pub GROUP_DM_AVATAR(GroupAvatar) -> Node;

    // P4 area-messages
    /// The channel in the address, or the message in it, or the thread beside it.
    pub CHANNEL_PAGE(()) -> Node;

    // P5 area-media
    /// Files, embeds, forwarded messages, stickers and reactions below a message's text.
    pub MESSAGE_ATTACHMENTS(MessageParts) -> Node;
    pub MESSAGE_POLL(Rc<Message>) -> Node;
    /// The line "the poll ended", with its result.
    pub POLL_RESULT_MESSAGE(Rc<Message>) -> Node;

    // P6 area-actions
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

    // P7 area-composer
    /// Instead of a message's text while it is edited.
    pub EDITING_MESSAGE_INPUT(EditingMessageInput) -> Node;

    // P8 area-pickers
    /// `checkEmojiAvailability`: given when this custom emoji cannot be used in the channel, with why if that is known.
    pub EMOJI_LOCK((Id, Rc<Channel>)) -> Option<Option<Str>>;
    pub EMOJI_POPOUT(EmojiPopout) -> Node;
    pub EMOJI_MENU(EmojiMenu);

    // P9 area-search
    pub OPEN_QUICK_SWITCHER(());

    // P10 area-profiles
    pub USER_POPOUT(UserPopout) -> Node;
    /// `PreloadableUserPopout` around a message's name or avatar, with the menu of a right click.
    pub AUTHOR_POPOUT(AuthorPopout) -> Node;
    pub USER_AREA_POPOUT(()) -> Node;
    pub CUSTOM_STATUS(CustomStatusShown) -> Node;
    /// `/users/<id>`: opens the profile over the page before it.
    pub OPEN_LINKED_PROFILE(Id);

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
    /// `useDirectCallJoinState`: how the call in this private channel can be joined, if there is one.
    pub JOINABLE_CALL(Id) -> Option<JoinableCall>;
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
#[derive(Clone)]
pub struct JoinableCall {
    pub label: Str,
    pub disabled: bool,
    pub join: Callback<()>,
}
