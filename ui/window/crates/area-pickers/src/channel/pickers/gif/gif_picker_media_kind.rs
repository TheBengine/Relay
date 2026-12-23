// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerMediaKind.ts

/// Whether the address names a file that ends so.
fn ends_as(value: &str, endings: &[&str]) -> bool {
    let is_address = value.contains("://");
    let path = value.split(['?', '#']).next().unwrap_or_default();
    let path = if is_address {
        path.split_once("://").and_then(|(_, rest)| rest.split_once('/')).map_or("", |(_, path)| path)
    } else {
        path
    };
    path.rsplit_once('.').is_some_and(|(_, ending)| endings.contains(&ending.to_lowercase().as_str()))
}

fn is_video_source_url(value: &str) -> bool {
    ends_as(value, &["mp4", "webm", "mov", "m4v"])
}

fn states_its_media_kind(value: &str) -> bool {
    is_video_source_url(value) || ends_as(value, &["gif", "webp", "png", "jpg", "jpeg", "avif"])
}

pub fn resolves_to_video(content_type: &str, proxy_src: &str, media_source_url: &str) -> bool {
    if content_type.starts_with("video/") {
        return true;
    }
    if content_type.starts_with("image/") {
        return false;
    }
    is_video_source_url(if states_its_media_kind(proxy_src) { proxy_src } else { media_source_url })
}

#[test]
fn kinds() {
    assert!(resolves_to_video("", "https://a.b/c.MP4?x=.gif", ""));
    assert!(!resolves_to_video("", "https://a.b/c.webp", "https://a.b/c.mp4"));
    assert!(resolves_to_video("", "https://a.webm/c", "/c.webm"));
    assert!(!resolves_to_video("image/gif", "/c.mp4", ""));
}
