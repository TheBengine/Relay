// SPDX-License-Identifier: AGPL-3.0-or-later

use base::Id;

/// The profile window of a person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserProfileWindow {
    pub user_id: Id,
    pub guild_id: Option<Id>,
    pub auto_focus_note: bool,
}

crate::slots! {
    pub USER_PROFILE(UserProfileWindow);
    /// Closes the profile window, and every popout and menu.
    pub CLOSE_USER_PROFILES(());
}
