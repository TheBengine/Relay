// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerGridData.ts and GifPickerTypes.ts

use base::wire::GifFormat;
use base::Str;
use shared::messaging::attachment_urls::fresh_when_ready;
use state::expressions::favorite_gif_types::{
    infer_format_content_type, pick_best_preview_format, FavoriteGifEntry, GifMedia, PreviewTileBox,
};
use state::expressions::favorite_meme::FavoriteMeme;
use state::expressions::gif_commands::{Gif, GifFeatured};
use state::expressions::gif_slug_utils::is_usable_media_source;
use std::rc::Rc;

const CATEGORY_TILE_RATIO: f64 = 96.0 / 200.0;
const DEFAULT_GIF_SIZE: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryKind {
    Favorites,
    Trending,
    Category,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GridItem {
    Category {
        kind: CategoryKind,
        title: Str,
        preview_url: Str,
        preview_proxy_src: Str,
        preview_content_type: Str,
    },
    Gif {
        gif: Rc<Gif>,
        content_type: Str,
        /// Among the favorites under this address.
        favorite_url: Option<Str>,
    },
    Skeleton(usize),
}

impl GridItem {
    pub fn key(&self) -> Str {
        match self {
            Self::Category { kind: CategoryKind::Favorites, .. } => "favorites".into(),
            Self::Category { kind: CategoryKind::Trending, .. } => "trending".into(),
            Self::Category { title, .. } => title.clone(),
            Self::Gif { favorite_url: Some(url), .. } => url.clone(),
            Self::Gif { gif, .. } if gif.id.is_empty() => gif.src.clone(),
            Self::Gif { gif, .. } => gif.id.clone(),
            Self::Skeleton(index) => format!("skeleton-{index}").into(),
        }
    }
    pub fn ratio(&self) -> f64 {
        match self {
            Self::Category { .. } => CATEGORY_TILE_RATIO,
            Self::Gif { gif, .. } => f64::from(gif.height) / f64::from(gif.width),
            Self::Skeleton(_) => 1.0,
        }
    }
}

pub struct FeaturedInput<'a> {
    pub featured: &'a GifFeatured,
    pub favorite_gifs: &'a [Rc<FavoriteGifEntry>],
    pub favorite_memes: &'a [Rc<FavoriteMeme>],
    pub use_saved_media_for_gif_favorites: bool,
    pub include_favorites_tile: bool,
    pub preview_seed: f64,
    pub favorite_title: Str,
    pub trending_title: Str,
}

fn fresh_stored_url(url: &str) -> Str {
    fresh_when_ready(url, true).unwrap_or_default()
}

fn best(media: &GifMedia) -> Option<(&str, &GifFormat)> {
    pick_best_preview_format(media, false, PreviewTileBox::default())
}

/// The first that says something.
fn first_of(all: &[&Str]) -> Str {
    all.iter().find(|text| !text.is_empty()).map(|text| (*text).clone()).unwrap_or_default()
}

pub fn build_result_items(gifs: &[Rc<Gif>], loading: bool, columns: usize) -> Vec<GridItem> {
    if loading && gifs.is_empty() {
        return (0..(columns * 3).max(12)).map(GridItem::Skeleton).collect();
    }
    let item = |gif: &Rc<Gif>| GridItem::Gif { gif: gif.clone(), content_type: Str::default(), favorite_url: None };
    gifs.iter().map(item).collect()
}

/// The newest first.
pub fn build_favorite_gif_items(provider: &Str, favorite_gifs: &[Rc<FavoriteGifEntry>]) -> Vec<GridItem> {
    let item = |entry: &Rc<FavoriteGifEntry>| {
        let (src, proxy_src, width, height, content_type) = match best(&entry.media) {
            Some((key, format)) => (
                fresh_stored_url(&format.src),
                fresh_stored_url(&format.proxy_src),
                format.width,
                format.height,
                infer_format_content_type(key).into(),
            ),
            None => {
                let usable = is_usable_media_source(&entry.proxy_url);
                let src = if usable { fresh_stored_url(&entry.proxy_url) } else { Str::default() };
                (src.clone(), src, entry.width, entry.height, entry.content_type.clone())
            }
        };
        let or_default = |size: u32| if size > 0 { size } else { DEFAULT_GIF_SIZE };
        let gif = Gif {
            id: entry.url.clone(),
            provider: provider.clone(),
            title: "GIF".into(),
            url: entry.url.clone(),
            src,
            proxy_src,
            width: or_default(width),
            height: or_default(height),
            media: entry.media.clone(),
            ..Gif::default()
        };
        GridItem::Gif { gif: Rc::new(gif), content_type, favorite_url: Some(entry.url.clone()) }
    };
    favorite_gifs.iter().rev().map(item).collect()
}

/// One of them, by a number from 0 to 1.
fn by_seed<T>(all: &[T], seed: f64) -> Option<&T> {
    all.get((seed * all.len() as f64).floor() as usize)
}

fn favorites_tile(input: &FeaturedInput) -> GridItem {
    let tile = |preview_url, preview_proxy_src, preview_content_type| GridItem::Category {
        kind: CategoryKind::Favorites,
        title: input.favorite_title.clone(),
        preview_url,
        preview_proxy_src,
        preview_content_type,
    };
    if input.use_saved_media_for_gif_favorites && input.favorite_gifs.is_empty() {
        let moves =
            |meme: &&Rc<FavoriteMeme>| meme.content_type.contains("gif") || meme.content_type.starts_with("video/");
        let moving: Vec<_> = input.favorite_memes.iter().filter(moves).collect();
        let Some(meme) = by_seed(&moving, input.preview_seed) else {
            return tile(Str::default(), Str::default(), Str::default());
        };
        let url = fresh_stored_url(&meme.url);
        return tile(url.clone(), url, meme.content_type.clone());
    }
    let Some(entry) = by_seed(input.favorite_gifs, input.preview_seed) else {
        let nothing = fresh_stored_url("");
        return tile(nothing.clone(), nothing, Str::default());
    };
    match best(&entry.media) {
        Some((key, format)) => tile(
            fresh_stored_url(&format.src),
            fresh_stored_url(&format.proxy_src),
            infer_format_content_type(key).into(),
        ),
        None => {
            let url = fresh_stored_url(&first_of(&[&entry.proxy_url, &entry.url]));
            let content_type = if entry.proxy_url.is_empty() { Str::default() } else { entry.content_type.clone() };
            tile(url.clone(), url, content_type)
        }
    }
}

pub fn build_featured_items(input: &FeaturedInput) -> Vec<GridItem> {
    let preview = |gif: Option<&Rc<Gif>>, src: Str, proxy_src: Str| {
        let format =
            gif.and_then(|gif| best(&gif.media)).map(|(_, format)| (format.src.clone(), format.proxy_src.clone()));
        format.or_else(|| gif.map(|gif| (gif.src.clone(), gif.proxy_src.clone()))).unwrap_or((src, proxy_src))
    };
    let tile = |kind, title: &Str, (preview_url, preview_proxy_src)| GridItem::Category {
        kind,
        title: title.clone(),
        preview_url,
        preview_proxy_src,
        preview_content_type: Str::default(),
    };
    let trending = preview(input.featured.gifs.first(), Str::default(), Str::default());
    let categories = input.featured.categories.iter().map(|category| {
        let found = preview(category.gif.as_ref(), category.src.clone(), category.proxy_src.clone());
        tile(CategoryKind::Category, &category.name, found)
    });
    let favorites = input.include_favorites_tile.then(|| favorites_tile(input));
    let trending = tile(CategoryKind::Trending, &input.trending_title, trending);
    favorites.into_iter().chain([trending]).chain(categories).collect()
}
