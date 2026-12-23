// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildMemberLayout.ts

#[derive(Default)]
pub struct GuildMemberLayoutStore {}

rx::store!(pub fn guild_member_layout() -> GuildMemberLayoutStore = GuildMemberLayoutStore::default(););
