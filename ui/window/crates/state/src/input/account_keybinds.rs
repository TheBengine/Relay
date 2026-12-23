// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/AccountKeybinds.ts

#[derive(Default)]
pub struct AccountKeybindsStore {}

rx::store!(pub fn account_keybinds() -> AccountKeybindsStore = AccountKeybindsStore::default(););
