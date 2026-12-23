// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/NavigationSideEffects.ts

#[derive(Default)]
pub struct NavigationSideEffectsStore {}

rx::store!(pub fn navigation_side_effects() -> NavigationSideEffectsStore = NavigationSideEffectsStore::default(););
