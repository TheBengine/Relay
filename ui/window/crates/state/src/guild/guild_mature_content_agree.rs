// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildMatureContentAgree.ts

#[derive(Default)]
pub struct GuildMatureContentAgreeStore {}

rx::store!(pub fn guild_mature_content_agree() -> GuildMatureContentAgreeStore = GuildMatureContentAgreeStore::default(););
