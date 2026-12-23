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



use std::cell::RefCell;
use std::rc::Rc;
use std::thread::LocalKey;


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
                empty(self.name);
                R::default()
            }
        }
    }

    pub fn is_filled(&self) -> bool {
        self.filled.with(|filled| filled.borrow().is_some())
    }
}

#[cold]
#[inline(never)]
fn empty(name: &str) {
    web_sys::console::warn_1(&format!("nothing fills {name} yet").into());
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

// ---- the lists, one file per part of `state`; a slot is used as `slots::NAME` ----
mod app;
/// What areas offer each other.
mod areas;
mod channel;
mod emoji;
mod guild;
mod keys;
mod member;
mod messages;
mod read;
mod sending;
mod synced;
mod user;
#[allow(unused_imports)] // a part may have none
pub use {app::*, areas::*, channel::*, emoji::*, guild::*, keys::*, member::*, messages::*, read::*, sending::*, synced::*, user::*};
