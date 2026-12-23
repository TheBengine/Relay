// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildVisits.ts

#[derive(Default)]
pub struct GuildVisitsStore {}

rx::store!(pub fn guild_visits() -> GuildVisitsStore = GuildVisitsStore::default(););
