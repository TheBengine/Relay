// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildVisitsRollout.ts

#[derive(Default)]
pub struct GuildVisitsRolloutStore {}

rx::store!(pub fn guild_visits_rollout() -> GuildVisitsRolloutStore = GuildVisitsRolloutStore::default(););
