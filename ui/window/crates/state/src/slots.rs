// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where one area opens or shows something of another without knowing its crate.
//!
//! Everything that crosses an area is listed here with what it needs. The owner
//! fills it once, in the `register()` of its crate; everybody else calls it:
//!
//! ```ignore
//! slots! {
//!     /// The profile window of a person.
//!     pub USER_PROFILE(UserProfile);
//!     /// The rows of a channel, in the message column.
//!     pub MESSAGES(MessagesProps) -> Node;
//! }
//! USER_PROFILE.fill(|asked| ...);                       // its owner
//! USER_PROFILE.call(UserProfile { user, guild: None }); // anybody
//! jsx! { <main>{MESSAGES.call(props)}</main> }
//! ```

use crate::{Channel, Guild, Message, User};
use base::{Id, Str};
use std::cell::RefCell;
use std::rc::Rc;
use std::thread::LocalKey;
use view::{Callback, Node};

pub type Filled<P, R> = RefCell<Option<Rc<dyn Fn(P) -> R>>>;

pub struct Slot<P: 'static, R: 'static = ()> {
    name: &'static str,
    filled: &'static LocalKey<Filled<P, R>>,
}

impl<P, R: Default> Slot<P, R> {
    #[doc(hidden)]
    pub const fn new(name: &'static str, filled: &'static LocalKey<Filled<P, R>>) -> Self {
        Self { name, filled }
    }

    pub fn fill(&self, f: impl Fn(P) -> R + 'static) {
        self.filled.with(|filled| *filled.borrow_mut() = Some(Rc::new(f)));
    }

    /// Nothing (an empty node, `false`, `None`) while the owner is not there yet.
    pub fn call(&self, asked: P) -> R {
        match self.filled.with(|filled| filled.borrow().clone()) {
            Some(f) => f(asked),
            None => {
                web_sys::console::warn_1(&format!("nothing fills {} yet", self.name).into());
                R::default()
            }
        }
    }

    pub fn is_filled(&self) -> bool {
        self.filled.with(|filled| filled.borrow().is_some())
    }
}

#[macro_export]
macro_rules! slots {
    ($($(#[$doc:meta])* $vis:vis $name:ident($props:ty) $(-> $answer:ty)?;)*) => {$(
        $(#[$doc])*
        $vis static $name: $crate::slots::Slot<$props $(, $answer)?> = {
            ::std::thread_local! {
                static FILLED: $crate::slots::Filled<$props, $crate::slots::Answer!($($answer)?)> = const { ::std::cell::RefCell::new(None) };
            }
            $crate::slots::Slot::new(stringify!($name), &FILLED)
        };
    )*};
}
#[doc(hidden)]
#[macro_export]
macro_rules! __slot_answer {
    () => { () };
    ($answer:ty) => { $answer };
}
#[doc(hidden)]
pub use crate::__slot_answer as Answer;

// ---- the list; keep it sorted by owner ----
slots! {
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

    // P6 area-actions
    /// `ExternalLinkWarningModal`
    pub WARN_OF_LINK(Str);

    // P8 area-pickers
    pub EMOJI_POPOUT(EmojiPopout) -> Node;
    pub EMOJI_MENU(EmojiMenu);

    // P9 area-search
    pub OPEN_QUICK_SWITCHER(());

    // P10 area-profiles
    pub USER_POPOUT(UserPopout) -> Node;
    pub USER_AREA_POPOUT(()) -> Node;
    pub CUSTOM_STATUS(CustomStatusShown) -> Node;
    /// `/users/<id>`: opens the profile over the page before it.
    pub OPEN_LINKED_PROFILE(Id);
    pub CLOSE_USER_PROFILES(());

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
