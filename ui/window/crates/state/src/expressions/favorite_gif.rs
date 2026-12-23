// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/state/FavoriteGif.ts

use crate::expressions::favorite_gif_types::*;
use base::wire::GifFormat;
use base::Str;
use host::synced::preferences::{FavoriteGifEntry as SyncedEntry, FavoriteGifSettings};
use host::synced::{field, synced_field, FAVORITE_GIF_MAX_ENCODED_BYTES};
use rx::Obs;
use std::collections::HashSet;
use std::rc::Rc;
use ui::utils::image_retention::unwrap_desktop_local_resource_url;
use ui_base::theme::attachment_cdn_url::parse_url;

/// The GIFs marked with a star.
#[derive(Default)]
pub struct FavoriteGifStore {
    favorite_gifs: Obs<Rc<[Rc<FavoriteGifEntry>]>>,
    save_gif_favorites_as_saved_media: Obs<bool>,
    has_seen_favorite_gif_first_time_prompt: Obs<bool>,
}

rx::store!(pub fn favorite_gif() -> FavoriteGifStore = FavoriteGifStore::default(););

/// An address that also another computer can open.
fn portable_url(value: &str) -> Option<Str> {
    let portable = unwrap_desktop_local_resource_url(value.trim()).trim().to_string();
    let url = parse_url(&portable)?;
    let is_plain =
        matches!(&*url.protocol(), "http:" | "https:") && url.username().is_empty() && url.password().is_empty();
    is_plain.then(|| portable.into())
}

fn portable_media(media: &GifMedia) -> GifMedia {
    let portable = media.iter().filter_map(|(key, format)| {
        let (src, proxy_src) = (portable_url(&format.src)?, portable_url(&format.proxy_src)?);
        (format.width > 0 && format.height > 0)
            .then(|| (key.clone(), GifFormat { src, proxy_src, width: format.width, height: format.height }))
    });
    portable.collect()
}

fn synced_entry(entry: &FavoriteGifEntry) -> Option<FavoriteGifEntry> {
    let url = portable_url(&entry.url)?;
    Some(slim_favorite_gif_entry(&FavoriteGifEntry {
        proxy_url: portable_url(&entry.proxy_url).unwrap_or_else(|| url.clone()),
        url,
        media: portable_media(&entry.media),
        placeholder: entry.placeholder.clone().filter(|placeholder| !placeholder.is_empty()),
        ..entry.clone()
    }))
}

fn synced_entries<'a>(entries: impl Iterator<Item = &'a FavoriteGifEntry>) -> Vec<FavoriteGifEntry> {
    let mut seen = HashSet::new();
    entries.filter_map(synced_entry).filter(|entry| seen.insert(entry.url.clone())).collect()
}

fn to_synced(entry: FavoriteGifEntry) -> SyncedEntry {
    // The formats are gone from it, see `slim_favorite_gif_entry`.
    SyncedEntry {
        url: entry.url,
        proxy_url: entry.proxy_url,
        width: entry.width,
        height: entry.height,
        content_type: entry.content_type,
        placeholder: entry.placeholder.unwrap_or_default(),
        ..Default::default()
    }
}

fn from_synced(entry: &SyncedEntry) -> FavoriteGifEntry {
    let media = entry.media.iter().map(|(key, format)| {
        let (src, proxy_src) = (format.src.clone(), format.proxy_src.clone());
        (key.to_string(), GifFormat { src, proxy_src, width: format.width, height: format.height })
    });
    FavoriteGifEntry {
        url: entry.url.clone(),
        proxy_url: entry.proxy_url.clone(),
        width: entry.width,
        height: entry.height,
        media: media.collect(),
        content_type: entry.content_type.clone(),
        placeholder: Some(entry.placeholder.clone()).filter(|placeholder| !placeholder.is_empty()),
    }
}

impl FavoriteGifStore {
    pub fn favorite_gifs(&self) -> Rc<[Rc<FavoriteGifEntry>]> {
        self.favorite_gifs.get()
    }
    pub fn save_gif_favorites_as_saved_media(&self) -> bool {
        self.save_gif_favorites_as_saved_media.get()
    }
    pub fn set_save_gif_favorites_as_saved_media(&self, value: bool) {
        self.save_gif_favorites_as_saved_media.set(value);
    }
    pub fn has_seen_favorite_gif_first_time_prompt(&self) -> bool {
        self.has_seen_favorite_gif_first_time_prompt.get()
    }
    pub fn set_has_seen_favorite_gif_first_time_prompt(&self, value: bool) {
        self.has_seen_favorite_gif_first_time_prompt.set(value);
    }

    pub fn total_count(&self) -> usize {
        self.favorite_gifs.get().len()
    }

    pub fn has_url(&self, url: &str) -> bool {
        self.find_by_url(url).is_some()
    }

    pub fn find_by_url(&self, url: &str) -> Option<Rc<FavoriteGifEntry>> {
        let target = strip_own_attachment_signature(url);
        self.favorite_gifs.get().iter().find(|entry| strip_own_attachment_signature(&entry.url) == target).cloned()
    }

    pub fn add_entry(&self, entry: &FavoriteGifEntry) {
        let stored = strip_favorite_gif_entry_signatures(entry);
        if !self.has_url(&stored.url) {
            let known = self.favorite_gifs.get_untracked();
            self.favorite_gifs.set(known.iter().cloned().chain([Rc::new(stored)]).collect());
        }
    }

    pub fn remove_by_url(&self, url: &str) {
        if !self.has_url(url) {
            return;
        }
        let target = strip_own_attachment_signature(url);
        let known = self.favorite_gifs.get_untracked();
        let kept = known.iter().filter(|entry| strip_own_attachment_signature(&entry.url) != target);
        self.favorite_gifs.set(kept.cloned().collect());
    }

    pub fn replace_all<'a>(&self, entries: impl IntoIterator<Item = &'a FavoriteGifEntry>) {
        let stored = entries.into_iter().map(|entry| Rc::new(strip_favorite_gif_entry_signatures(entry)));
        self.favorite_gifs.set(stored.collect());
    }

    fn to_message(&self) -> FavoriteGifSettings {
        FavoriteGifSettings {
            entries: synced_entries(self.favorite_gifs.get().iter().map(|entry| &**entry))
                .into_iter()
                .map(to_synced)
                .collect(),
            save_as_saved_media: self.save_gif_favorites_as_saved_media.get(),
            seen_first_time_prompt: self.has_seen_favorite_gif_first_time_prompt.get(),
            ..Default::default()
        }
    }

    fn apply_message(&self, message: &FavoriteGifSettings) {
        let entries: Vec<_> = message.entries.iter().map(from_synced).collect();
        self.favorite_gifs.set(synced_entries(entries.iter()).into_iter().map(Rc::new).collect());
        self.save_gif_favorites_as_saved_media.set(message.save_as_saved_media);
        self.has_seen_favorite_gif_first_time_prompt.set(message.seen_first_time_prompt);
    }
}

pub fn start() {
    synced_field(field::FAVORITE_GIFS, favorite_gif(), FavoriteGifStore::to_message, FavoriteGifStore::apply_message)
        .max_encoded_bytes(FAVORITE_GIF_MAX_ENCODED_BYTES)
        .start();
}
