// SPDX-License-Identifier: AGPL-3.0-or-later

//! The large profile.

mod actions;
mod media_header;
mod mutual_item;
mod profile_body;
mod user_note_editor;
mod user_profile_modal;

use state::slots::{self, UserProfileWindow};
use state::user::profile::Profile;
use state::user::profile_display_utils::ProfilePreviewOverrides;
use state::user::user_profile_commands::can_open_user_profile_surface;
use state::User;
use std::rc::Rc;
use ui::commands::modal_commands::{self, modal};
use user_profile_modal::UserProfileModal;
use view::prelude::*;

/// A profile as it will be: nothing is fetched, and nothing on it can be edited.
#[derive(Clone, PartialEq)]
pub struct Preview {
    pub user: Rc<User>,
    pub profile: Rc<Profile>,
    pub overrides: ProfilePreviewOverrides,
}

pub fn open_preview(preview: Preview) {
    modal_commands::push(modal(move || jsx! { <UserProfileModal userId={preview.user.id} preview={preview.clone()} /> }));
}

fn open(window: UserProfileWindow) {
    let UserProfileWindow { user_id, guild_id, auto_focus_note } = window;
    modal_commands::push(modal(move || jsx! {
        <UserProfileModal userId={user_id} guildId={guild_id} autoFocusNote={auto_focus_note} />
    }));
}

pub fn register() {
    slots::USER_PROFILE.fill(open);
    slots::CLOSE_USER_PROFILES.fill(|()| modal_commands::pop_all_by_type::<UserProfileModal>());
    slots::OPEN_LINKED_PROFILE.fill(|user_id| {
        if untracked(can_open_user_profile_surface) {
            open(UserProfileWindow { user_id, guild_id: None, auto_focus_note: false });
        }
    });
}
