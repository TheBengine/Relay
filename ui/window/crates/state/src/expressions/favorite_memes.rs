// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/state/FavoriteMemes.ts

use crate::expressions::favorite_meme::FavoriteMeme;
use base::Id;
use rx::Obs;
use std::rc::Rc;

/// Saved media, the newest first.
#[derive(Default)]
pub struct FavoriteMemesStore {
    memes: Obs<Rc<[Rc<FavoriteMeme>]>>,
    fetched: Obs<bool>,
}

rx::store!(pub fn favorite_memes() -> FavoriteMemesStore = FavoriteMemesStore::default(););

impl FavoriteMemesStore {
    pub fn memes(&self) -> Rc<[Rc<FavoriteMeme>]> {
        self.memes.get()
    }
    pub fn fetched(&self) -> bool {
        self.fetched.get()
    }

    pub fn load_favorite_memes(&self, favorite_memes: &[FavoriteMeme]) {
        rx::batch(|| {
            self.memes.set(favorite_memes.iter().cloned().map(Rc::new).collect());
            self.fetched.set(true);
        });
    }

    pub fn reset(&self) {
        rx::batch(|| {
            self.memes.set(Rc::default());
            self.fetched.set(false);
        });
    }

    pub fn create_meme(&self, meme: &FavoriteMeme) {
        let known = self.memes.get_untracked();
        self.memes.set(std::iter::once(Rc::new(meme.clone())).chain(known.iter().cloned()).collect());
    }

    pub fn update_meme(&self, meme: &FavoriteMeme) {
        let mut memes = self.memes.get_untracked().to_vec();
        if let Some(place) = memes.iter_mut().find(|known| known.id == meme.id) {
            *place = Rc::new(meme.clone());
            self.memes.set(memes.into());
        }
    }

    pub fn delete_meme(&self, meme_id: Id) {
        let known = self.memes.get_untracked();
        self.memes.set(known.iter().filter(|meme| meme.id != meme_id).cloned().collect());
    }
}
