// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the menu under the community's name and its right-click menu share.

use base::{Id, Permissions};
use state::permissions::permission::On;
use state::user::user_guild_settings_commands::toggle_hide_muted_channels;
use state::{permission, user_guild_settings};

pub fn can_access_guild_settings(guild: Id) -> bool {
    let one_of = [
        Permissions::MANAGE_GUILD,
        Permissions::MANAGE_ROLES,
        Permissions::VIEW_AUDIT_LOG,
        Permissions::MANAGE_WEBHOOKS,
        Permissions::MANAGE_EXPRESSIONS,
        Permissions::CREATE_EXPRESSIONS,
        Permissions::BAN_MEMBERS,
    ];
    one_of.into_iter().any(|one| permission().can(one, On::either(None, Some(guild))))
}

pub fn set_hide_muted_channels(guild: Id, hidden: bool) {
    if hidden != rx::untracked(|| user_guild_settings().get_settings_for_scope(Some(guild)).hide_muted_channels) {
        toggle_hide_muted_channels(Some(guild));
    }
}
