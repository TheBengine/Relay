// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/markdown_parser/ts/ResolveLinkUrl.ts

use crate::js::{is_space, trim};
use crate::web::{parse, without_login, Address};

const SPECIAL_PROTOCOLS: [&str; 3] = ["mailto:", "tel:", "sms:"];
const APP_PROTOCOL: &str = "fluxer:";

fn has_special_protocol(url: &str) -> bool {
    SPECIAL_PROTOCOLS.iter().any(|protocol| url.starts_with(protocol))
}

fn address(url: &str) -> Option<Address> {
    if url.contains("://") { parse(url) } else { None }
}

fn normalize_url(url: &str) -> String {
    if has_special_protocol(url) {
        return url.trim_end_matches('/').to_owned();
    }
    address(url).map_or_else(|| url.to_owned(), |address| address.href)
}

fn is_valid_url(url: &str) -> bool {
    has_special_protocol(url)
        || address(url).is_some_and(|address| {
            matches!(address.protocol.as_str(), "http:" | "https:" | "mailto:" | "tel:" | "sms:" | APP_PROTOCOL)
        })
}

fn convert_to_ascii_url(url: &str) -> String {
    if has_special_protocol(url) || url.starts_with("fluxer://") || !url.contains("://") {
        return url.to_owned();
    }
    without_login(url).unwrap_or_else(|| url.to_owned())
}

fn starts_with_url(text: &str) -> bool {
    // As many UTF-16 units as "https://" has.
    if text.encode_utf16().take(8).count() < 8 {
        return false;
    }
    if ["http://", "https://", "fluxer://"].iter().any(|prefix| text.starts_with(prefix)) {
        return true;
    }
    let after = text.strip_prefix(APP_PROTOCOL).and_then(|rest| rest.chars().next());
    after.is_some_and(|c| matches!(c, '/' | '_' | '-') || c.is_ascii_alphanumeric())
}

fn points_elsewhere(link_text: &str, url: &str) -> bool {
    let (Some(target), Some(shown)) = (parse(&normalize_url(url)), parse(trim(link_text))) else { return true };
    !(target.origin == shown.origin
        && target.pathname == shown.pathname
        && target.search == shown.search
        && target.hash == shown.hash)
}

/// A link that was written as its own address without `https://`.
pub fn is_bare_link(link_text: &str, url: &str) -> bool {
    url.to_lowercase() == format!("https://{link_text}").to_lowercase()
}

/// The address a link leads to, or `None` when it must not be a link: an
/// unknown protocol, or a text that shows another address than it opens.
pub fn resolve_link_url(raw_url: &str, link_text: &str) -> Option<String> {
    let url = normalize_url(raw_url);
    if !is_valid_url(&url)
        || (raw_url.starts_with('/') && !raw_url.starts_with("//"))
        || (starts_with_url(trim(link_text)) && points_elsewhere(link_text, raw_url))
    {
        return None;
    }
    for protocol in ["tel:", "sms:"] {
        if let Some(number) = url.strip_prefix(protocol) {
            if !number.starts_with('+') {
                return Some(url);
            }
            let kept = number.chars().filter(|c| !(is_space(*c) || matches!(c, '-' | '(' | ')')));
            return Some(protocol.chars().chain(kept).collect());
        }
    }
    Some(convert_to_ascii_url(&url))
}
