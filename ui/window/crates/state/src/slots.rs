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

slots! {
    // P1
    /// Goes to a channel or a message, past the age and access gates.
    pub OPEN_CHANNEL(OpenChannel);
    /// What a link inside the window does instead of opening the browser.
    pub IN_APP_LINK(InAppLink) -> Option<Callback>;
    /// `handleDeepLinkUrl`: settings and pages of the window.
    pub OPEN_DEEP_LINK(Str);
    pub OPEN_ROLES_PAGE(Id);
    pub SHOW_ACCESS_DENIED(());
    // P2
    pub CHANNEL_ICON(ChannelIcon) -> Node;
    pub CHANNEL_MENU(ChannelMenu);
    // P6
    /// `ExternalLinkWarningModal`
    pub WARN_OF_LINK(Str);
    // P8
    pub EMOJI_POPOUT(EmojiPopout) -> Node;
    pub EMOJI_MENU(EmojiMenu);
    // P10
    pub USER_POPOUT(UserPopout) -> Node;
}
