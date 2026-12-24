// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ApiAttachmentUrl.ts

use crate::runtime_config;
use base::Str;
use ui_base::theme::attachment_cdn_url::{parse_endpoint, parse_url};
use view::web::Url;

const ACCESS_TOKEN_PARAMETER: &str = "mt";

pub fn is_api_proxied_attachments_enabled() -> bool {
    let snapshot = runtime_config().get_snapshot_or_null();
    snapshot.is_some_and(|snapshot| snapshot.features.proxy_attachments_through_api == Some(true))
}

fn starts_with_digits(text: &str) -> Option<&str> {
    let rest = text.trim_start_matches(|letter: char| letter.is_ascii_digit());
    (rest.len() < text.len()).then_some(rest)
}

/// `/v1/channels/..` is `/channels/..`
fn without_version(path: &str) -> &str {
    path.strip_prefix("/v").and_then(starts_with_digits).filter(|rest| rest.starts_with('/')).unwrap_or(path)
}

fn is_attachment_route(path: &str) -> bool {
    let after_name = || {
        let rest = starts_with_digits(path.strip_prefix("/channels/")?)?;
        starts_with_digits(rest.strip_prefix("/attachments/")?)?.strip_prefix('/')
    };
    let lower = path.to_ascii_lowercase();
    after_name().is_some_and(|name| !name.is_empty() && !name.starts_with('/'))
        && !["%2e", "%2f", "%5c"].iter().any(|hidden| lower.contains(hidden))
}

fn parse_api_attachment_url(url: &str) -> Option<Url> {
    if !is_api_proxied_attachments_enabled() {
        return None;
    }
    let endpoint = parse_endpoint(&runtime_config().get_snapshot_or_null()?.api_endpoint)?;
    let url = parse_url(url)?;
    if url.origin() != endpoint.origin || !url.username().is_empty() || !url.password().is_empty() {
        return None;
    }
    let base_path = if endpoint.base_path == "/" { "" } else { &endpoint.base_path };
    let path = url.pathname();
    let route_path = without_version(path.strip_prefix(base_path).filter(|rest| rest.starts_with('/'))?);
    is_attachment_route(route_path).then_some(url)
}

pub fn is_api_attachment_url(url: &str) -> bool {
    parse_api_attachment_url(url).is_some()
}

pub fn without_attachment_token(url: &str) -> Str {
    match parse_api_attachment_url(url) {
        Some(url) if url.search_params().has(ACCESS_TOKEN_PARAMETER) => {
            url.search_params().delete(ACCESS_TOKEN_PARAMETER);
            url.href().into()
        }
        _ => Str::from(url.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes() {
        let is = |path| is_attachment_route(without_version(path));
        assert!(is("/v1/channels/5/attachments/6/a.png") && is("/channels/5/attachments/6/a/b"));
        assert!(!is("/v/channels/5/attachments/6/a.png") && !is("/v1channels/5/attachments/6/a"));
        assert!(!is("/channels/5/attachments/6/") && !is("/channels/x/attachments/6/a"));
        assert!(!is("/channels/5/attachments/6/a%2Fb") && !is("/channels/5/attachments/6//a"));
    }
}
