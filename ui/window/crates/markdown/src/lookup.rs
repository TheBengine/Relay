// SPDX-License-Identifier: AGPL-3.0-or-later

//! Everything the message text asks of the window's state, in one place. The
//! crate `state` answers it (`fill`); without an answer nobody is known and
//! the settings are those of a new account. Answers are read while drawing,
//! so what they read there is followed.

use base::{Id, Str};
use icons::{IconRef, Weight};
use std::cell::RefCell;
use std::rc::Rc;

/// The person's settings that change how a text looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub locale: Str,
    pub regional_format: Option<Str>,
    /// `TimeFormatTypes`
    pub time_format: u32,
    /// `TimestampFormatTypes`
    pub timestamp_format: u32,
    pub message_display_compact: bool,
    /// `RenderSpoilers`
    pub render_spoilers: u32,
}

impl Default for Settings {
    fn default() -> Self {
        use base::constants::user_constants::{render_spoilers, time_format_types, timestamp_format_types};
        Self {
            locale: "en-GB".into(),
            regional_format: None,
            time_format: time_format_types::AUTO,
            timestamp_format: timestamp_format_types::AUTO,
            message_display_compact: false,
            render_spoilers: render_spoilers::ON_CLICK,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub id: Id,
    /// `ChannelTypes`
    pub kind: u32,
    /// Of a private one, who is in it.
    pub name: Str,
    pub guild_id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guild {
    pub id: Id,
    pub name: Str,
    pub icon_url: Option<Str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Role {
    pub name: Str,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Emoji {
    pub id: Id,
    pub guild_id: Option<Id>,
    pub name: Str,
    pub animated: bool,
}

/// An address of the window itself, drawn as a pill instead of its text.
#[derive(Clone, PartialEq)]
pub enum AppLink {
    /// `parseUserSettingsDeepLink`, with the names `SettingsConstants` gives them.
    Settings { tab: Str, section: Option<Str>, icon: Option<IconRef>, weight: Weight },
    /// `parseAppPageLink`
    Page { label: Str, icon: IconRef },
    /// `parseMessageJumpLink`, `parseChannelJumpLink`; `scope` is a community or `@me`.
    Jump { scope: Str, channel: Str, message: Option<Str> },
}

pub trait Lookup {
    fn settings(&self) -> Settings {
        Settings::default()
    }
    /// What a person is called there: `NicknameUtils.getNickname`, else their display name.
    fn user_name(&self, _user: Id, _guild: Option<Id>, _channel: Option<Id>) -> Option<Str> {
        None
    }
    fn channel(&self, _channel: Id) -> Option<Channel> {
        None
    }
    fn role(&self, _guild: Id, _role: Id) -> Option<Role> {
        None
    }
    fn selected_guild(&self) -> Option<Id> {
        None
    }
    fn emoji(&self, _emoji: Id) -> Option<Emoji> {
        None
    }
    fn can_manage_messages(&self, _channel: Id) -> bool {
        false
    }
    fn guild(&self, _guild: Id) -> Option<Guild> {
        None
    }
    /// Whether a thread or a forum may stand as a mention (`isMentionableThreadFeatureChannel`).
    fn mentions_thread(&self, _channel: &Channel) -> bool {
        false
    }
    /// `shouldShowSelfAssignableRolesEntry`
    fn has_roles_page(&self, _guild: Id) -> bool {
        false
    }
    /// `useShouldAnimate({kind: 'emoji'})`
    fn animates_emojis(&self, _message_hovered: bool) -> bool {
        true
    }
    /// `getTwemojiURL`
    fn unicode_emoji_url(&self, _code_points: &str) -> Option<Str> {
        None
    }
    /// `buildCustomEmojiURL`
    fn custom_emoji_url(&self, _emoji: &str, _animated: bool, _size: u32) -> Option<Str> {
        None
    }
    fn app_link(&self, _url: &str) -> Option<AppLink> {
        None
    }
    /// A link leads to a channel nobody has loaded: `loadThreadsForMessages`.
    fn want_channel(&self, _guild: &str, _channel: &str) {}
    /// Invitations are covered while the screen is shown to others.
    fn hides_link(&self, _url: &str) -> bool {
        false
    }
    /// `TrustedDomain.isTrustedDomain`
    fn trusts(&self, _host: &str) -> bool {
        false
    }
    /// `AttachmentUrlRefresher.fresh(url, {refreshUnsigned: true})`
    fn fresh_url(&self, url: &str) -> Str {
        url.to_owned().into()
    }
    /// `AttachmentUrlRefresher.warm`
    fn warm_url(&self, _url: &str) {}
}

struct Nobody;
impl Lookup for Nobody {}

thread_local! {
    static FILLED: RefCell<Rc<dyn Lookup>> = RefCell::new(Rc::new(Nobody));
}

pub fn fill(lookup: impl Lookup + 'static) {
    FILLED.with(|filled| *filled.borrow_mut() = Rc::new(lookup));
}

pub(crate) fn lookup() -> Rc<dyn Lookup> {
    FILLED.with(|filled| filled.borrow().clone())
}
