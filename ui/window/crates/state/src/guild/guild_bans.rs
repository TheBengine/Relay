// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildBans.ts

use base::Id;
use rx::ObsMap;
use std::collections::HashSet;

/// Bans and their ends that this window was told of. The source keeps them too, and nothing reads them.
#[derive(Default)]
pub struct GuildBansStore {
    banned_users_by_guild: ObsMap<Id, HashSet<Id>>,
}

impl GuildBansStore {
    pub fn note_ban(&self, guild_id: Id, user_id: Id) {
        if self.banned_users_by_guild.update(&guild_id, |users| users.insert(user_id)).is_none() {
            self.banned_users_by_guild.insert(guild_id, HashSet::from([user_id]));
        }
    }

    pub fn note_unban(&self, guild_id: Id, user_id: Id) {
        let left = self.banned_users_by_guild.update(&guild_id, |users| {
            users.remove(&user_id);
            users.len()
        });
        if left == Some(0) {
            self.banned_users_by_guild.remove(&guild_id);
        }
    }

    pub fn reset(&self) {
        self.banned_users_by_guild.clear();
    }
}

rx::store!(pub fn guild_bans() -> GuildBansStore = GuildBansStore::default(););
