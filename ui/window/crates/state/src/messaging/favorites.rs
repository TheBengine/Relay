// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/Favorites.ts

#[derive(Default)]
pub struct FavoritesStore {}

rx::store!(pub fn favorites() -> FavoritesStore = FavoritesStore::default(););
