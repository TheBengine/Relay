// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMediaFavorite.tsx

use crate::expressions::modals::meme_modals::{open_add_favorite_meme_modal, NewFavoriteMeme};
use state::expressions::favorite_gif_commands::{
    add_favorite_gif_from_media, remove_favorite_gif_by_url, FavoriteGifFromMediaParams,
};
use state::expressions::favorite_meme_commands::delete_favorite_meme;
use state::expressions::favorite_meme_utils::{find_favorited_meme, FavoritedBy};
use state::slots::MediaFavorite;
use state::{favorite_gif, favorite_memes};
use view::prelude::untracked;

fn saved_as(media: &MediaFavorite) -> Option<base::Id> {
    let by = FavoritedBy { content_hash: media.content_hash.as_deref(), gif_provider: None, gif_slug: None };
    find_favorited_meme(&favorite_memes().memes(), by).map(|meme| meme.id)
}

/// Followed while drawing.
pub fn is_favorite(media: MediaFavorite) -> bool {
    match media.gif.as_ref().filter(|gif| !gif.url.is_empty()) {
        Some(gif) if favorite_gif().has_url(&gif.url) => true,
        Some(_) if !favorite_gif().save_gif_favorites_as_saved_media() => false,
        _ => saved_as(&media).is_some(),
    }
}

pub fn toggle_favorite(media: MediaFavorite) {
    if let Some(gif) = media.gif.as_ref().filter(|gif| !gif.url.is_empty()) {
        if untracked(|| favorite_gif().has_url(&gif.url)) {
            remove_favorite_gif_by_url(&gif.url);
            return;
        }
        if !untracked(|| favorite_gif().save_gif_favorites_as_saved_media()) {
            add_favorite_gif_from_media(FavoriteGifFromMediaParams {
                url: gif.url.clone(),
                proxy_url: Some(gif.proxy_url.clone()).filter(|url| !url.is_empty()),
                width: Some(gif.width as u32),
                height: Some(gif.height as u32),
                media: Default::default(),
                placeholder: None,
            });
            return;
        }
    }
    if let Some(meme) = untracked(|| saved_as(&media)) {
        view::spawn(async move { drop(delete_favorite_meme(meme).await) });
        return;
    }
    if let (Some(channel_id), Some(message_id)) = (media.channel_id, media.message_id) {
        open_add_favorite_meme_modal(NewFavoriteMeme {
            channel_id,
            message_id,
            attachment_id: media.attachment_id,
            embed_index: media.embed_index,
            default_name: media.default_name,
            default_alt_text: media.default_alt_text.unwrap_or_default(),
        });
    }
}
