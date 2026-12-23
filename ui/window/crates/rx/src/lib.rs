// SPDX-License-Identifier: AGPL-3.0-or-later

//! Observable state, the part MobX plays in the TypeScript window.
//!
//! A value that is read while a component renders (or while a [`Computed`] or
//! an [`autorun`] runs) is remembered as something that component depends on;
//! writing a different value runs it again. Everything is single-threaded.

mod computed;
mod graph;
mod map;
mod obs;
mod reaction;

pub use computed::Computed;
pub use graph::{batch, is_batching, untracked, Observer};
pub use map::{ObsMap, ObsSet};
pub use obs::Obs;
pub use reaction::{autorun, reaction, when, Disposer};

/// A store that lives as long as the page: `store!(pub fn guilds() -> Guilds = Guilds::new());`
/// gives a function that answers the same `&'static Guilds` every time.
#[macro_export]
macro_rules! store {
    ($(#[$meta:meta])* $vis:vis fn $name:ident() -> $ty:ty = $init:expr;) => {
        $(#[$meta])*
        $vis fn $name() -> &'static $ty {
            ::std::thread_local! {
                static STORE: &'static $ty = ::std::boxed::Box::leak(::std::boxed::Box::new($init));
            }
            STORE.with(|store| *store)
        }
    };
}
