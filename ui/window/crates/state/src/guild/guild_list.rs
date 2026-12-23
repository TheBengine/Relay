// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildList.ts

#[derive(Default)]
pub struct GuildListStore {}

rx::store!(pub fn guild_list() -> GuildListStore = GuildListStore::default(););
