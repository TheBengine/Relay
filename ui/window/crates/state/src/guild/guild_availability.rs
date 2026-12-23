// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildAvailability.ts

#[derive(Default)]
pub struct GuildAvailabilityStore {}

rx::store!(pub fn guild_availability() -> GuildAvailabilityStore = GuildAvailabilityStore::default(););
