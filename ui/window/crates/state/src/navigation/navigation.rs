// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/Navigation.ts

#[derive(Default)]
pub struct NavigationStore {}

rx::store!(pub fn navigation() -> NavigationStore = NavigationStore::default(););
