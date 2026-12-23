// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/utils/GuildCommunityUtils.ts

use base::Id;

/// Whether this is the one community of a server that has only one. Relay has no such servers.
pub fn is_stock_community_guild(_guild_id: Id) -> bool {
    false
}
