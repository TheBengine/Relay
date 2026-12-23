// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/commands/FavoriteGifCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::SharedWork;
use crate::expressions::favorite_gif_types::*;
use crate::expressions::gif_slug_utils::is_provider_page_url;
use crate::favorite_gif;
use crate::slots::{ErrorDialog, Toast, ERROR_DIALOG, TOAST};
use base::constants::app_constants::ME;
use base::constants::limit_constants::MAX_FAVORITE_GIFS;
use base::{tr, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

static LOGGER: Logger = Logger::new("FavoriteGifs");

thread_local! {
    static LAST_PREVIEW_REFRESH_SIGNATURE: RefCell<String> = const { RefCell::new(String::new()) };
    static PREVIEW_REFRESH: RefCell<Option<SharedWork<()>>> = const { RefCell::new(None) };
}

#[derive(Clone, Debug, Default)]
pub struct FavoriteGifFromMediaParams {
    pub url: Str,
    pub proxy_url: Option<Str>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub media: GifMedia,
    pub placeholder: Option<Str>,
}

fn is_full() -> bool {
    favorite_gif().total_count() >= MAX_FAVORITE_GIFS as usize
}

fn add_favorite_gif(entry: FavoriteGifEntry) {
    if favorite_gif().has_url(&entry.url) {
        return;
    }
    if is_full() {
        ERROR_DIALOG.call(ErrorDialog {
            title: tr!("You're at the favourite GIF limit"),
            message: tr!("You're at the favourite GIF limit."),
        });
        return;
    }
    favorite_gif().add_entry(&entry);
    TOAST.call(Toast { kind: "success", text: tr!("Added to favourite GIFs") });
    LOGGER.debug(format!("Added favorite GIF {}", entry.url));
}

pub fn add_favorite_gif_from_media(params: FavoriteGifFromMediaParams) {
    let entry = match pick_canonical_preview_format(&params.media) {
        Some((key, format)) => FavoriteGifEntry {
            proxy_url: format.proxy_src.clone(),
            width: format.width,
            height: format.height,
            content_type: Str::Static(infer_format_content_type(key)),
            ..Default::default()
        },
        None => FavoriteGifEntry {
            proxy_url: params.proxy_url.unwrap_or_default(),
            width: params.width.unwrap_or(0),
            height: params.height.unwrap_or(0),
            ..Default::default()
        },
    };
    rx::untracked(|| {
        add_favorite_gif(FavoriteGifEntry {
            url: params.url,
            media: params.media,
            placeholder: params.placeholder,
            ..entry
        })
    });
}

pub fn remove_favorite_gif_by_url(url: &str) {
    if !rx::untracked(|| favorite_gif().has_url(url)) {
        return;
    }
    rx::untracked(|| favorite_gif().remove_by_url(url));
    TOAST.call(Toast { kind: "success", text: tr!("Removed from favourite GIFs") });
    LOGGER.debug(format!("Removed favorite GIF {url}"));
}

pub async fn resolve_gif_urls(urls: &[Str]) -> Result<Vec<FavoriteGifEntry>, Error> {
    #[derive(Deserialize)]
    struct Resolved {
        entries: Vec<FavoriteGifEntry>,
    }
    if urls.is_empty() {
        return Ok(Vec::new());
    }
    let request = http::post(endpoints::user_favorite_gifs_resolve(ME)).json(&json!({ "urls": urls }));
    request.send::<Resolved>().await.map(|resolved| resolved.entries)
}

pub async fn refresh_favorite_gif_previews() {
    if let Some(running) = PREVIEW_REFRESH.with_borrow(Clone::clone) {
        return running.wait().await;
    }
    let known = rx::untracked(|| favorite_gif().favorite_gifs());
    let candidates: Vec<Str> =
        known.iter().filter(|entry| needs_preview_refresh(entry)).map(|entry| entry.url.clone()).collect();
    let signature = candidates.join("\n");
    if signature.is_empty() || LAST_PREVIEW_REFRESH_SIGNATURE.with_borrow(|last| *last == signature) {
        return;
    }
    let work = SharedWork::start(async move {
        match resolve_gif_urls(&candidates).await {
            Ok(resolved) if !resolved.is_empty() => {
                replace_previews(&candidates, resolved);
                LAST_PREVIEW_REFRESH_SIGNATURE.set(signature);
            }
            Ok(_) => {}
            Err(error) => LOGGER.warn(format!("Failed to refresh favorite GIF previews: {}", error.text())),
        }
        PREVIEW_REFRESH.set(None);
    });
    PREVIEW_REFRESH.set(Some(work.clone()));
    work.wait().await;
}

fn replace_previews(urls: &[Str], resolved: Vec<FavoriteGifEntry>) {
    let replacements: HashMap<&Str, Rc<FavoriteGifEntry>> =
        urls.iter().zip(resolved.into_iter().map(Rc::new)).collect();
    let known = rx::untracked(|| favorite_gif().favorite_gifs());
    let mut seen = HashSet::new();
    let next = known.iter().map(|entry| &**replacements.get(&entry.url).unwrap_or(entry));
    favorite_gif().replace_all(next.filter(|entry| seen.insert(entry.url.clone())));
}

fn needs_preview_refresh(entry: &FavoriteGifEntry) -> bool {
    if pick_canonical_preview_format(&entry.media).is_some() {
        return false;
    }
    entry.proxy_url.is_empty()
        || is_provider_page_url(&entry.proxy_url)
        || entry.width == 0
        || entry.height == 0
        || !(entry.content_type.starts_with("image/") || entry.content_type.starts_with("video/"))
}
