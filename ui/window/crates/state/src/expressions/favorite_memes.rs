// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/state/FavoriteMemes.ts

#[derive(Default)]
pub struct FavoriteMemesStore {}

rx::store!(pub fn favorite_memes() -> FavoriteMemesStore = FavoriteMemesStore::default(););
