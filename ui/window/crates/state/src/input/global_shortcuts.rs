// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/GlobalShortcuts.ts

#[derive(Default)]
pub struct GlobalShortcutsStore {}

rx::store!(pub fn global_shortcuts() -> GlobalShortcutsStore = GlobalShortcutsStore::default(););
