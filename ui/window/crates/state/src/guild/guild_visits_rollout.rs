// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildVisitsRollout.ts

#[derive(Default)]
pub struct GuildVisitsRolloutStore {}

impl GuildVisitsRolloutStore {
    /// An experiment of Fluxer's own service; without its answer the source says no.
    pub fn enabled(&self) -> bool {
        false
    }
}

rx::store!(pub fn guild_visits_rollout() -> GuildVisitsRolloutStore = GuildVisitsRolloutStore::default(););
