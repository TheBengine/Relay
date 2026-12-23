// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/commands/GifCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use crate::expressions::favorite_gif_types::{null_is_nothing, GifMedia};
use crate::runtime_config;
use crate::user::locale_utils::get_current_locale;
use base::Str;
use host::http::{self, Error, Reply, Request};
use host::log::Logger;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

static LOGGER: Logger = Logger::new("GIF");

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Gif {
    pub id: Str,
    pub slug: Str,
    pub provider: Str,
    pub title: Str,
    pub url: Str,
    pub src: Str,
    pub proxy_src: Str,
    pub width: u32,
    pub height: u32,
    #[serde(deserialize_with = "null_is_nothing")]
    pub media: GifMedia,
    pub placeholder: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GifCategory {
    pub name: Str,
    pub src: Str,
    pub proxy_src: Str,
    pub gif: Option<Rc<Gif>>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GifFeatured {
    pub categories: Vec<GifCategory>,
    pub gifs: Vec<Rc<Gif>>,
}

thread_local! {
    static FEATURED: RefCell<HashMap<Str, Rc<GifFeatured>>> = RefCell::default();
}

fn provider() -> Str {
    rx::untracked(|| runtime_config().gif_provider())
}

fn locale() -> Str {
    rx::untracked(get_current_locale)
}

fn apply_provider_headers(reply: &Reply) {
    let Some(name) = reply.header("x-fluxer-gif-provider").filter(|name| !name.is_empty()) else { return };
    let attribution_required = reply.header("x-fluxer-gif-provider-attribution-required").map(|text| text == "true");
    let display_name = reply.header("x-fluxer-gif-provider-display-name");
    rx::untracked(|| runtime_config().apply_gif_provider_headers(name, display_name, attribution_required));
}

async fn ask<T: DeserializeOwned>(request: Request) -> Result<T, Error> {
    let (body, reply) = request.query("locale", locale()).send_with_reply().await?;
    apply_provider_headers(&reply);
    Ok(body)
}

pub async fn search(q: &str) -> Result<Vec<Rc<Gif>>, Error> {
    ask(http::get(endpoints::GIFS_SEARCH).query("q", q)).await.or_log(LOGGER, "Failed to search for GIFs")
}

pub async fn get_featured() -> Result<Rc<GifFeatured>, Error> {
    if let Some(cached) = FEATURED.with_borrow(|cache| cache.get(&provider()).cloned()) {
        return Ok(cached);
    }
    let answer = ask(http::get(endpoints::GIFS_FEATURED)).await;
    let featured: Rc<GifFeatured> = Rc::new(answer.or_log(LOGGER, "Failed to fetch featured GIF content")?);
    FEATURED.with_borrow_mut(|cache| cache.insert(provider(), featured.clone()));
    Ok(featured)
}

pub async fn get_trending() -> Result<Vec<Rc<Gif>>, Error> {
    ask(http::get(endpoints::GIFS_TRENDING)).await.or_log(LOGGER, "Failed to fetch trending GIFs")
}

pub async fn register_share(id: &str, q: &str) {
    let request = http::post(endpoints::GIFS_REGISTER_SHARE).json(&json!({ "id": id, "q": q, "locale": locale() }));
    if let Ok(reply) = request.reply().await.or_log(LOGGER, "Failed to register GIF share") {
        apply_provider_headers(&reply);
    }
}

pub async fn suggest(q: &str) -> Result<Vec<Str>, Error> {
    ask(http::get(endpoints::GIFS_SUGGEST).query("q", q)).await.or_log(LOGGER, "Failed to get GIF search suggestions")
}
