// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildSettingsModal.ts

#[derive(Default)]
pub struct GuildSettingsModalStore {}

rx::store!(pub fn guild_settings_modal() -> GuildSettingsModalStore = GuildSettingsModalStore::default(););
