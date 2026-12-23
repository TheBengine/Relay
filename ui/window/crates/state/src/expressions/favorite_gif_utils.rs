// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/FavoriteGifUtils.ts

use crate::expressions::favorite_meme::FavoriteMeme;
use crate::expressions::favorite_meme_utils::{find_favorited_meme, FavoritedBy};
use std::rc::Rc;

pub fn find_favorite_meme_for_gif(
    memes: &[Rc<FavoriteMeme>],
    gif_provider: Option<&str>,
    primary_gif_slug: Option<&str>,
    fallback_gif_slug: Option<&str>,
) -> Option<Rc<FavoriteMeme>> {
    let find = |gif_slug| find_favorited_meme(memes, FavoritedBy { gif_provider, gif_slug, content_hash: None });
    let fallback = fallback_gif_slug.filter(|slug| !slug.is_empty() && fallback_gif_slug != primary_gif_slug);
    find(primary_gif_slug).or_else(|| find(Some(fallback?)))
}

pub fn is_gif_favorite_active(
    has_url_only_favorite: bool,
    has_saved_media_favorite: bool,
    save_as_saved_media: bool,
) -> bool {
    has_url_only_favorite || (save_as_saved_media && has_saved_media_favorite)
}
