// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserGuildSettings.ts

#[derive(Default)]
pub struct UserGuildSettingsStore {}

rx::store!(pub fn user_guild_settings() -> UserGuildSettingsStore = UserGuildSettingsStore::default(););
