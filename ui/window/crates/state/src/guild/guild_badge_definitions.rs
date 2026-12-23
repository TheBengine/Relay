// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildBadgeDefinitions.ts

#[derive(Default)]
pub struct GuildBadgeDefinitionsStore {}

rx::store!(pub fn guild_badge_definitions() -> GuildBadgeDefinitionsStore = GuildBadgeDefinitionsStore::default(););
