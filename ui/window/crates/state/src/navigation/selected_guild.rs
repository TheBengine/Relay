// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/SelectedGuild.ts

#[derive(Default)]
pub struct SelectedGuildStore {}

rx::store!(pub fn selected_guild() -> SelectedGuildStore = SelectedGuildStore::default(););
