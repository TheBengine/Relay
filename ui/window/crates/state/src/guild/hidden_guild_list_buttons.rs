// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/HiddenGuildListButtons.ts

#[derive(Default)]
pub struct HiddenGuildListButtonsStore {}

rx::store!(pub fn hidden_guild_list_buttons() -> HiddenGuildListButtonsStore = HiddenGuildListButtonsStore::default(););
