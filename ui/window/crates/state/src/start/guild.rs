// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{guild, permissions};

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    guild::guild_mature_content_agree::start();
    guild::guild_member_layout::start();
    guild::hidden_guild_list_buttons::start();
    permissions::permission_layout::start();
    permissions::media_permission::start();
}
