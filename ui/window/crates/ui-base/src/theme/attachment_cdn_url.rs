// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/AttachmentCdnUrl.ts: what the user's own CSS needs of it

use view::web::Url;

pub const ATTACHMENT_URL_REFRESH_MARGIN_MS: f64 = 3_600_000.0;
const ATTACHMENT_PATH_SEGMENT: &str = "/attachments/";

pub struct EndpointInfo {
    pub base_path: String,
    pub origin: String,
}

pub fn parse_url(value: &str) -> Option<Url> {
    Url::new(value).ok()
}

pub fn parse_endpoint(endpoint: &str) -> Option<EndpointInfo> {
    let url = parse_url(endpoint)?;
    let path = url.pathname();
    let base = if path.len() > 1 { path.strip_suffix('/').unwrap_or(&path) } else { &path };
    let base_path = if base.is_empty() { "/" } else { base }.to_string();
    Some(EndpointInfo { base_path, origin: url.origin() })
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn is_attachment_cdn_url(value: &str, media_endpoint: &str) -> bool {
    if !value.contains(ATTACHMENT_PATH_SEGMENT) {
        return false;
    }
    let (Some(endpoint), Some(url)) = (parse_endpoint(media_endpoint), parse_url(value)) else { return false };
    if !url.username().is_empty() || !url.password().is_empty() || url.origin() != endpoint.origin {
        return false;
    }
    let base = if endpoint.base_path == "/" { "" } else { &endpoint.base_path };
    let path = url.pathname();
    let Some(rest) = path.strip_prefix(base).and_then(|rest| rest.strip_prefix(ATTACHMENT_PATH_SEGMENT)) else {
        return false;
    };
    match rest.split('/').collect::<Vec<_>>().as_slice() {
        [channel, attachment, rest @ ..] => {
            !rest.is_empty() && is_digits(channel) && is_digits(attachment) && rest.iter().all(|part| !part.is_empty())
        }
        _ => false,
    }
}

fn form_decode_name(name: &str) -> String {
    base::text::decode_uri_component(&name.replace('+', " ")).unwrap_or_else(|| name.to_string())
}

/// The address without what the server signed it with; other fields stay as they are.
pub fn strip_attachment_signature(url: &str) -> String {
    let (head, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let (base, query) = head.split_once('?').unwrap_or((head, ""));
    let is_kept = |field: &&str| {
        let name = field.split_once('=').map_or(*field, |(name, _)| name);
        !field.is_empty() && *field != "=" && !matches!(&*form_decode_name(name), "ex" | "is" | "hm" | "uc")
    };
    let kept: Vec<&str> = query.split('&').filter(is_kept).collect();
    let mark = if kept.is_empty() { "" } else { "?" };
    format!("{base}{mark}{}{fragment}", kept.join("&"))
}

/// `attachmentUrlMayNeedRefresh`
pub fn attachment_url_may_need_refresh(url: &str, now_ms: f64) -> bool {
    let is_old = |ends_at| ends_at <= now_ms + ATTACHMENT_URL_REFRESH_MARGIN_MS;
    url.contains(ATTACHMENT_PATH_SEGMENT) && attachment_url_expires_at(url).is_none_or(is_old)
}

/// When the signature of an attachment's address ends, in ms since 1970.
pub fn attachment_url_expires_at(url: &str) -> Option<f64> {
    let head = url.split('#').next().unwrap_or_default();
    let query = head.split_once('?').map_or("", |(_, query)| query);
    let mut found: [Vec<&str>; 4] = Default::default();
    for field in query.split('&').filter(|field| !field.is_empty()) {
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        let name = form_decode_name(name);
        if let Some(place) = ["ex", "is", "hm", "uc"].iter().position(|known| *known == name) {
            found[place].push(value);
        }
    }
    let hex =
        |text: &str, length| text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    let [ex, is, hm, uc] = &found;
    let ([ex], [is], [hm]) = (ex.as_slice(), is.as_slice(), hm.as_slice()) else { return None };
    if !hex(is, 8) || !hex(hm, 64) {
        return None;
    }
    match uc.as_slice() {
        [] if hex(ex, 8) => u32::from_str_radix(ex, 16).ok().map(|seconds| f64::from(seconds) * 1000.0),
        ["dp"] if *ex == "0" => Some(f64::INFINITY),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_is_taken_away() {
        let strip = strip_attachment_signature;
        assert_eq!(strip("https://m/attachments/1/2/a.png?ex=1&is=2&hm=3"), "https://m/attachments/1/2/a.png");
        assert_eq!(strip("https://m/a?w=1&ex=1&=&&%68m=2&b#ex=1"), "https://m/a?w=1&b#ex=1");
        assert_eq!(strip("https://m/a?#x"), "https://m/a#x");
        assert!(attachment_url_may_need_refresh("https://m/attachments/1/2/a.png", 0.0));
        assert!(!attachment_url_may_need_refresh("https://m/a.png", 0.0));
    }
}
