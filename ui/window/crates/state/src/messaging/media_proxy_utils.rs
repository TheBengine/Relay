// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MediaProxyUtils.ts and MessagingUrlUtils.ts

//! Addresses of pictures, with the size and form asked of the server. Fluxer's desktop app wraps them once more; Relay does not.

use crate::app::network_origin::Address;
use crate::runtime_config;
use base::constants::media_proxy_image_sizes::MEDIA_PROXY_IMAGE_SIZES;
use base::Str;

pub const MEDIA_PROXY_IMAGE_SIZE_LADDER: &[u32] = MEDIA_PROXY_IMAGE_SIZES;
pub const LARGEST_MEDIA_PROXY_IMAGE_SIZE: u32 = MEDIA_PROXY_IMAGE_SIZES[MEDIA_PROXY_IMAGE_SIZES.len() - 1];
const MEDIA_PROXY_DOWNSCALE_TOLERANCE: f64 = 1.1;
const MEDIA_PROXY_DOWNSCALE_MIN_DPR: f64 = 2.0;

pub fn snap_media_proxy_image_size(css_pixels: f64, allow_downscale: bool) -> u32 {
    snap_for_screen(css_pixels, allow_downscale, media_device_pixel_ratio())
}

fn snap_for_screen(css_pixels: f64, allow_downscale: bool, device_pixel_ratio: f64) -> u32 {
    let target = css_pixels * device_pixel_ratio;
    if allow_downscale && device_pixel_ratio >= MEDIA_PROXY_DOWNSCALE_MIN_DPR {
        let below = MEDIA_PROXY_IMAGE_SIZE_LADDER.iter().take_while(|rung| f64::from(**rung) <= target).last();
        if let Some(below) = below.filter(|below| target / f64::from(**below) <= MEDIA_PROXY_DOWNSCALE_TOLERANCE) {
            return *below;
        }
    }
    MEDIA_PROXY_IMAGE_SIZE_LADDER.iter().find(|rung| target <= f64::from(**rung)).copied().unwrap_or(LARGEST_MEDIA_PROXY_IMAGE_SIZE)
}

pub fn media_device_pixel_ratio() -> f64 {
    #[cfg(target_arch = "wasm32")]
    let ratio = view::dom::window().device_pixel_ratio();
    #[cfg(not(target_arch = "wasm32"))]
    let ratio = 1.0_f64;
    if ratio.is_finite() && ratio > 0.0 {
        ratio
    } else {
        1.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MediaProxyOptions {
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub format: Option<&'static str>,
    /// `high`, `low` or `lossless`.
    pub quality: Option<&'static str>,
    pub animated: bool,
}

/// `application/x-www-form-urlencoded`, as `URLSearchParams` writes it.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(char::from(byte)),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let pair = text.get(at + 1..at + 3).filter(|pair| pair.bytes().all(|b| b.is_ascii_hexdigit()));
        match (byte, pair.and_then(|pair| u8::from_str_radix(pair, 16).ok())) {
            (b'%', Some(value)) => {
                out.push(value);
                at += 2;
            }
            (b'+', _) => out.push(b' '),
            _ => out.push(*byte),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sets the keys that have a value and removes the others; the rest of the address stays.
fn change_query(url: &str, changes: &[(&str, Option<String>)]) -> String {
    let (rest, hash) = url.split_at(url.find('#').unwrap_or(url.len()));
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut pairs: Vec<(String, String)> = Vec::new();
    for part in query.split('&').filter(|part| !part.is_empty()) {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        pairs.push((decode(name), decode(value)));
    }
    for (name, value) in changes {
        let first = pairs.iter().position(|(known, _)| known == name);
        let mut at = 0;
        pairs.retain(|(known, _)| {
            at += 1;
            known != name || (value.is_some() && Some(at - 1) == first)
        });
        match (value, first.and_then(|first| pairs.get_mut(first))) {
            (Some(value), Some(pair)) => pair.1.clone_from(value),
            (Some(value), None) => pairs.push((name.to_string(), value.clone())),
            (None, _) => {}
        }
    }
    let query: Vec<String> = pairs.iter().map(|(name, value)| format!("{}={}", encode(name), encode(value))).collect();
    let mark = if query.is_empty() { "" } else { "?" };
    format!("{path}{mark}{}{hash}", query.join("&"))
}

fn resolve_proxy_dimension(value: Option<f64>) -> Option<String> {
    let pixels = value.filter(|value| value.is_finite())?.ceil();
    (pixels > 0.0).then(|| base::numbers::plain(pixels))
}

fn is_svg(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    path.to_lowercase().ends_with(".svg")
}

pub fn build_media_proxy_url(original_url: &str, options: MediaProxyOptions) -> Str {
    let as_url = Address::parse(original_url).map(|url| url.to_string());
    let Some(url) = as_url.filter(|url| !is_svg(url)) else { return original_url.to_string().into() };
    let text = |value: Option<&'static str>| value.filter(|value| !value.is_empty()).map(str::to_string);
    let mut changes = vec![
        ("format", text(options.format)),
        ("width", resolve_proxy_dimension(options.width)),
        ("height", resolve_proxy_dimension(options.height)),
        ("quality", text(options.quality)),
    ];
    changes.retain(|(_, value)| value.is_some());
    changes.push(("animated", options.animated.then(|| "true".to_string())));
    change_query(&url, &changes).into()
}

/// The server keeps the proportions, so the width is enough.
pub fn build_fit_inside_media_proxy_url(original_url: &str, options: MediaProxyOptions) -> Str {
    let height = if options.width.is_some() { None } else { options.height };
    build_media_proxy_url(original_url, MediaProxyOptions { height, ..options })
}

pub fn strip_media_proxy_params(proxy_url: &str) -> Str {
    change_query(proxy_url, &["width", "height", "format", "quality", "animated"].map(|name| (name, None))).into()
}

/// The size in the address itself comes before the one given.
fn variant_dimensions(proxy_url: &str, width: Option<f64>, height: Option<f64>) -> (Option<f64>, Option<f64>) {
    let query = proxy_url.split('#').next().and_then(|url| url.split_once('?')).map_or("", |(_, query)| query);
    let read = |wanted: &str| {
        let value = query.split('&').filter_map(|part| part.split_once('=')).find(|(name, _)| *name == wanted)?.1;
        let pixels = decode(value).trim().parse::<f64>().ok().filter(|value| value.is_finite())?.ceil();
        (pixels > 0.0).then_some(pixels)
    };
    match (read("width"), read("height")) {
        (None, None) => (width, height),
        own => own,
    }
}

type Build = fn(&str, MediaProxyOptions) -> Str;

fn variant(build: Build, proxy_url: &str, width: Option<f64>, height: Option<f64>, animated: bool) -> Str {
    if proxy_url.is_empty() {
        return Str::EMPTY;
    }
    let (width, height) = variant_dimensions(proxy_url, width, height);
    let format = if animated { None } else { Some("webp") };
    build(&strip_media_proxy_params(proxy_url), MediaProxyOptions { width, height, format, quality: None, animated })
}

pub fn build_animated_image_proxy_url(proxy_url: &str, width: Option<f64>, height: Option<f64>) -> Str {
    variant(build_media_proxy_url, proxy_url, width, height, true)
}
pub fn build_fitted_animated_image_proxy_url(proxy_url: &str, width: Option<f64>, height: Option<f64>) -> Str {
    variant(build_fit_inside_media_proxy_url, proxy_url, width, height, true)
}
pub fn build_static_gif_preview_url(proxy_url: &str, width: Option<f64>, height: Option<f64>) -> Str {
    variant(build_media_proxy_url, proxy_url, width, height, false)
}
pub fn build_fitted_static_gif_preview_url(proxy_url: &str, width: Option<f64>, height: Option<f64>) -> Str {
    variant(build_fit_inside_media_proxy_url, proxy_url, width, height, false)
}

/// `setPathQueryParams` and `setUrlQueryParams`: keys without a value are passed over.
pub fn set_path_query_params(path: &str, query: &[(&str, Option<String>)]) -> Str {
    let given: Vec<_> = query.iter().filter(|(_, value)| value.is_some()).cloned().collect();
    if given.is_empty() {
        return path.to_string().into();
    }
    change_query(path, &given).into()
}

pub fn media_url(path: &str, options: MediaProxyOptions) -> Str {
    build_media_proxy_url(&format!("{}/{path}", runtime_config().media_endpoint()), options)
}
pub fn webhook_url(webhook_id: base::Id, token: &str) -> Str {
    format!("{}/webhooks/{webhook_id}/{token}", runtime_config().api_public_endpoint()).into()
}
pub fn marketing_url(path: &str) -> Str {
    format!("{}/{path}", runtime_config().marketing_endpoint()).into()
}
pub fn admin_url(path: &str) -> Str {
    format!("{}/{path}", runtime_config().admin_endpoint()).into()
}
pub fn web_app_url(path: &str) -> Str {
    let base = runtime_config().web_app_base_url();
    let (base, path) = (base.trim_end_matches('/'), path.trim_start_matches('/'));
    if path.is_empty() {
        base.to_string().into()
    } else {
        format!("{base}/{path}").into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_queries() {
        assert_eq!(snap_for_screen(40.0, false, 1.0), 40);
        assert_eq!(snap_for_screen(41.0, false, 1.0), 44);
        assert_eq!(snap_for_screen(41.0, true, 2.0), 80, "82 is within a tenth of 80");
        assert_eq!(snap_for_screen(45.0, true, 2.0), 96);
        assert_eq!(snap_for_screen(1e6, false, 1.0), 16384);
        let wide = MediaProxyOptions { width: Some(99.2), height: Some(50.0), format: Some("webp"), ..Default::default() };
        let url = "https://relay.example/media/a%20b.png?size=1&animated=true&x=a%20b#top";
        assert_eq!(
            build_media_proxy_url(url, wide),
            "https://relay.example/media/a%20b.png?size=1&x=a+b&format=webp&width=100&height=50#top"
        );
        assert_eq!(build_fit_inside_media_proxy_url("https://a.b/c.gif", wide), "https://a.b/c.gif?format=webp&width=100");
        assert_eq!(build_media_proxy_url("https://a.b/c.SVG?x=1", wide), "https://a.b/c.SVG?x=1");
        assert_eq!(build_media_proxy_url("data:image/png;base64,AA", wide), "data:image/png;base64,AA");
        assert_eq!(
            build_animated_image_proxy_url("https://a.b/c.gif?format=webp&width=30&height=20", Some(1.0), None),
            "https://a.b/c.gif?width=30&height=20&animated=true"
        );
        assert_eq!(set_path_query_params("stickers/1.webp", &[("size", Some("320".into())), ("no", None)]), "stickers/1.webp?size=320");
    }
}
