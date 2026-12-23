// SPDX-License-Identifier: AGPL-3.0-or-later

//! Everything the message text asks of the window's state, in one place. The
//! crate `state` answers it (`fill`); without an answer nobody is known and
//! the settings are those of a new account. Answers are read while drawing,
//! so what they read there is followed.

use base::{Id, Str};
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
    pub name: Str,
    pub guild_id: Option<Id>,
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
