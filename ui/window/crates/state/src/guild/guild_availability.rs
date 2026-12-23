// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildAvailability.ts

use base::{wire, Id};
use rx::ObsSet;

#[derive(Default)]
pub struct GuildAvailabilityStore {
    pub unavailable_guilds: ObsSet<Id>,
    pub degraded_guilds: ObsSet<Id>,
}

impl GuildAvailabilityStore {
    pub fn set_guild_available(&self, guild_id: Id) {
        self.unavailable_guilds.remove(&guild_id);
    }

    pub fn set_guild_unavailable(&self, guild_id: Id) {
        rx::batch(|| {
            self.degraded_guilds.remove(&guild_id);
            self.unavailable_guilds.insert(guild_id);
        });
    }

    pub fn set_guild_degraded(&self, guild_id: Id, degraded: bool) {
        if degraded {
            self.degraded_guilds.insert(guild_id);
        } else {
            self.degraded_guilds.remove(&guild_id);
        }
    }

    pub fn handle_guild_availability(&self, guild_id: Id, unavailable: bool, unavailable_hidden: bool) {
        if unavailable && !unavailable_hidden {
            self.set_guild_unavailable(guild_id);
        } else {
            self.set_guild_available(guild_id);
        }
    }

    pub fn load_unavailable_guilds(&self, guilds: &[wire::GuildReady]) {
        let gone = |guild: &&wire::GuildReady| guild.unavailable.or(false) && !guild.unavailable_hidden.or(false);
        let degraded = |guild: &&wire::GuildReady| guild.degraded.or(false) && !guild.unavailable.or(false);
        rx::batch(|| {
            self.unavailable_guilds.replace(guilds.iter().filter(gone).map(|guild| guild.id));
            self.degraded_guilds.replace(guilds.iter().filter(degraded).map(|guild| guild.id));
        });
    }

    /// Of a kept picture of the last session: every community with whether it was unavailable.
    pub fn hydrate_from_snapshot(&self, guilds: &[(Id, bool)]) {
        rx::batch(|| {
            self.unavailable_guilds.replace(guilds.iter().filter(|(_, gone)| *gone).map(|(id, _)| *id));
            self.degraded_guilds.clear();
        });
    }

    pub fn total_unavailable_guilds(&self) -> usize {
        self.unavailable_guilds.len()
    }
}

rx::store!(pub fn guild_availability() -> GuildAvailabilityStore = GuildAvailabilityStore::default(););
