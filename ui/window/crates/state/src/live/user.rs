// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/events/*.ts

use crate::live::news::{tell, News};
use crate::user::own_profile_badges_commands;
use crate::*;
use base::wire;

/// The session keeps the name and picture in the list of accounts itself.
pub(super) fn handle_user_update(data: &wire::User) {
    users().handle_user_update(data, false);
    if cfg!(target_arch = "wasm32") && users().current_user().is_some_and(|me| me.id == data.id) {
        own_profile_badges_commands::refresh_if_settings_changed();
    }
    //LATER messaging_messages().handle_user_update(data.id);
    permission().handle_user_update(data.id);
    tell(News::PlacesChanged);
    guild_verification().handle_user_update();
}

pub(super) fn handle_user_settings_update(data: &wire::UserSettings) {
    user_settings().update_user_settings(data, true);
    guild_list().sort_guilds();
}

pub(super) fn handle_user_guild_settings_update(data: &wire::UserGuildSettings) {
    user_guild_settings().handle_user_guild_settings_update(data);
    //LATER guild_read_state().handle_user_guild_settings_update();
}
