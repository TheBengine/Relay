// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildReadState.ts

#[derive(Default)]
pub struct GuildReadStateStore {}

rx::store!(pub fn guild_read_state() -> GuildReadStateStore = GuildReadStateStore::default(););
