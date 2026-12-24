// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/TenorUtils.ts

use base::text::decode_uri_component;
use base::Str;
use ui_base::theme::attachment_cdn_url::parse_url;

fn normalise_tenor_slug_id(value: &str) -> Option<Str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let slug = trimmed.strip_prefix('/').unwrap_or(trimmed);
    if slug.to_lowercase().starts_with("view/") {
        return Some(slug.trim_end_matches('/').to_string().into());
    }
    (!slug.contains('/')).then(|| format!("view/{slug}").into())
}

/// `en` or `pt-BR`
fn is_locale(part: &str) -> bool {
    let is_two = |part: &str| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_alphabetic());
    part.split_once('-').map_or_else(|| is_two(part), |(language, country)| is_two(language) && is_two(country))
}

fn viewed_slug(path: &str) -> Option<&str> {
    let mut parts = path.split('/').skip(1).peekable();
    parts.next_if(|part| is_locale(part));
    parts.next_if(|part| part.eq_ignore_ascii_case("view"))?;
    parts.next().filter(|slug| !slug.is_empty())
}

pub fn extract_tenor_slug_id(url: &str) -> Option<Str> {
    let Some(parsed) = parse_url(url) else { return normalise_tenor_slug_id(url) };
    if !matches!(&*parsed.hostname().to_lowercase(), "tenor.com" | "www.tenor.com") {
        return None;
    }
    let path = parsed.pathname();
    let Some(slug) = decode_uri_component(viewed_slug(&path)?) else { return normalise_tenor_slug_id(url) };
    let slug = slug.trim();
    (!slug.is_empty()).then(|| format!("view/{slug}").into())
}

pub fn build_tenor_share_url(tenor_slug_id: &str) -> Str {
    let trimmed = tenor_slug_id.trim();
    if trimmed.is_empty() {
        return Str::Static("https://tenor.com/");
    }
    match extract_tenor_slug_id(trimmed).or_else(|| normalise_tenor_slug_id(trimmed)) {
        Some(slug) => format!("https://tenor.com/{slug}").into(),
        None => trimmed.to_string().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(viewed_slug("/view/cat-1"), Some("cat-1"));
        assert_eq!(viewed_slug("/pt-BR/view/cat-1/x"), Some("cat-1"));
        assert!(viewed_slug("/eng/view/cat").is_none() && viewed_slug("/view/").is_none());
        assert_eq!(normalise_tenor_slug_id(" /View/cat// ").as_deref(), Some("View/cat"));
        assert_eq!(normalise_tenor_slug_id("cat").as_deref(), Some("view/cat"));
        assert!(normalise_tenor_slug_id("a/b").is_none());
    }
}
