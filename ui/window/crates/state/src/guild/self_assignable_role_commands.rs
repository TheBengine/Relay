// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/commands/SelfAssignableRoleCommands.ts

use crate::navigation::{router_utils, routes};
use crate::self_assignable_role_editor;
use base::Id;

pub fn open_self_assignable_roles_page(guild_id: Id, edit: bool) {
    if edit {
        self_assignable_role_editor().request_open(guild_id);
    }
    router_utils::transition_to(routes::guild_roles(guild_id));
}
