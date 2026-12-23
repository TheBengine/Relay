// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildBans.ts

#[derive(Default)]
pub struct GuildBansStore {}

rx::store!(pub fn guild_bans() -> GuildBansStore = GuildBansStore::default(););
