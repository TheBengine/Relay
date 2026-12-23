// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildCount.ts

#[derive(Default)]
pub struct GuildCountStore {}

rx::store!(pub fn guild_count() -> GuildCountStore = GuildCountStore::default(););
