// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildVerification.ts

#[derive(Default)]
pub struct GuildVerificationStore {}

rx::store!(pub fn guild_verification() -> GuildVerificationStore = GuildVerificationStore::default(););
