// SPDX-License-Identifier: AGPL-3.0-or-later

use base::{Id, Str};
use std::rc::Rc;

/// The profile window of a person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserProfileWindow {
    pub user_id: Id,
    pub guild_id: Option<Id>,
    pub auto_focus_note: bool,
}

/// The key with which an account is won back, shown once.
#[derive(Clone)]
pub struct RecoveryKit {
    pub recovery_key: Str,
    pub created_at: f64,
    pub username: Option<Str>,
    pub discriminator: Option<Str>,
    /// `created` or `replaced`.
    pub reason: &'static str,
    pub on_done: Option<Rc<dyn Fn()>>,
}

crate::slots! {
    pub USER_PROFILE(UserProfileWindow);
    /// Closes the profile window, and every popout and menu.
    pub CLOSE_USER_PROFILES(());
    pub RECOVERY_KIT(RecoveryKit);
}
