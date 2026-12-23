// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/KlipyUtils.ts

use base::text::{decode_uri_component, encode_uri_component};
use base::Str;
use ui_base::theme::attachment_cdn_url::parse_url;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KlipyType {
    #[default]
    Gif,
    Clip,
}

fn parse_klipy_path(url: &str) -> Option<(KlipyType, String)> {
    let url = parse_url(url)?;
    if !matches!(&*url.hostname().to_lowercase(), "klipy.com" | "www.klipy.com") {
        return None;
    }
    let path = url.pathname();
    let mut parts = path.split('/').skip(1);
    let kind = match &*parts.next()?.to_ascii_lowercase() {
        "gif" | "gifs" => KlipyType::Gif,
        "clip" | "clips" => KlipyType::Clip,
        _ => return None,
    };
    let slug = decode_uri_component(parts.next()?)?.trim().to_string();
    (!slug.is_empty()).then_some((kind, slug))
}

pub fn extract_klipy_slug(url: &str) -> Option<Str> {
    parse_klipy_path(url).map(|(_, slug)| slug.into())
}

pub fn build_klipy_share_url(slug: &str, kind: KlipyType) -> Str {
    let slug = slug.trim();
    if slug.is_empty() {
        return Str::Static("https://klipy.com/gifs");
    }
    let (kind, slug) = parse_klipy_path(slug).unwrap_or_else(|| (kind, slug.to_string()));
    let path = if kind == KlipyType::Clip { "clips" } else { "gifs" };
    format!("https://klipy.com/{path}/{}", encode_uri_component(&slug)).into()
}

fn title(slug: &str) -> Str {
    let word = |word: &str| {
        let mut letters = word.chars();
        letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
    };
    slug.split('-').map(word).collect::<Vec<_>>().join(" ").into()
}

/// `/\/([^/]+?)(?:\.[^.]+)?$/`: also the host, when only one dot follows its first part.
fn last_name(url: &str) -> Option<&str> {
    url.match_indices('/').find_map(|(slash, _)| {
        let rest = url.get(slash + 1..)?;
        let part = rest.split('/').next().filter(|part| !part.is_empty())?;
        let ends = part.char_indices().skip(1).map(|(at, _)| at).chain([part.len()]);
        let is_end = |at: &usize| {
            let after = rest.get(*at..).unwrap_or_default();
            after.is_empty() || after.strip_prefix('.').is_some_and(|end| !end.is_empty() && !end.contains('.'))
        };
        part.get(..ends.into_iter().find(is_end)?)
    })
}

pub fn parse_title_from_url(url: &str) -> Str {
    if url.is_empty() {
        return Str::default();
    }
    if let Some((_, slug)) = parse_klipy_path(url) {
        return title(&slug);
    }
    last_name(url).map_or(Str::Static("GIF"), title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(last_name("https://a.b.com/x/good-cat.gif"), Some("good-cat"));
        assert_eq!(last_name("https://a.com/x"), Some("a"));
        assert_eq!(last_name("nothing"), None);
        assert_eq!(title("good-cat"), "Good Cat");
    }
}
