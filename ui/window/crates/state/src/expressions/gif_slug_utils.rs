// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/GifSlugUtils.ts

use crate::expressions::klipy_utils::{build_klipy_share_url, extract_klipy_slug, KlipyType};
use crate::expressions::tenor_utils::{build_tenor_share_url, extract_tenor_slug_id};
use base::Str;

fn extract_slug_from_url(provider: &str, url: &str) -> Option<Str> {
    match provider {
        "klipy" => extract_klipy_slug(url),
        "tenor" => extract_tenor_slug_id(url),
        _ => None,
    }
}

pub fn is_provider_page_url(url: &str) -> bool {
    !url.is_empty() && ["klipy", "tenor"].iter().any(|provider| extract_slug_from_url(provider, url).is_some())
}

fn looks_like_url(value: &str) -> bool {
    let start = value.trim().get(..8).or_else(|| value.trim().get(..7)).unwrap_or_default().to_ascii_lowercase();
    start.starts_with("http://") || start.starts_with("https://")
}

pub fn is_usable_media_source(url: &str) -> bool {
    looks_like_url(url) && !is_provider_page_url(url)
}

fn normalize_slug_for_provider(provider: &str, raw: Option<&str>) -> Option<Str> {
    let trimmed = raw.map(str::trim).filter(|raw| !raw.is_empty())?;
    if looks_like_url(trimmed) {
        return extract_slug_from_url(provider, trimmed);
    }
    Some(trimmed.to_string().into())
}

pub fn resolve_share_id(provider: &str, id: &str, slug: Option<&str>, url: Option<&str>) -> Option<Str> {
    normalize_slug_for_provider(provider, slug)
        .or_else(|| extract_slug_from_url(provider, url.filter(|url| !url.is_empty())?))
        .or_else(|| (!id.is_empty()).then(|| id.to_string().into()))
}

pub fn build_share_url(provider: &str, slug: &str) -> Option<Str> {
    match provider {
        "klipy" => Some(build_klipy_share_url(slug, KlipyType::Gif)),
        "tenor" => Some(build_tenor_share_url(slug)),
        _ => None,
    }
}

pub fn resolve_share_url(provider: &str, url: &str, slug: Option<&str>) -> Str {
    normalize_slug_for_provider(provider, slug)
        .and_then(|slug| build_share_url(provider, &slug))
        .or_else(|| build_share_url(provider, &extract_slug_from_url(provider, url)?))
        .unwrap_or_else(|| url.to_string().into())
}
