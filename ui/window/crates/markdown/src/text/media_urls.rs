// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/SpoilerUtils.ts, the part about addresses. Relay signs no attachment
// addresses, so there is no signature to take off.

use super::refs::parse_message_markdown_refs;
use base::constants::channel_constants::message_embed_types::RICH;
use base::wire::Embed;
use base::Str;
use web_sys::Url;

const YOUTUBE_HOSTS: [&str; 5] =
    ["www.youtube.com", "youtube.com", "m.youtube.com", "music.youtube.com", "youtu.be"];
const YOUTUBE_ID_PATH_PREFIXES: [&str; 4] = ["/shorts/", "/v/", "/embed/", "/live/"];

fn youtube_video_id(url: &Url) -> Option<String> {
    let (host, path) = (url.hostname(), url.pathname());
    if !YOUTUBE_HOSTS.contains(&host.as_str()) {
        return None;
    }
    let first = |rest: &str| rest.split('/').next().map(str::to_owned);
    let id = if host == "youtu.be" {
        first(path.strip_prefix('/').unwrap_or(&path))
    } else if let Some(rest) = YOUTUBE_ID_PATH_PREFIXES.iter().find_map(|prefix| path.strip_prefix(prefix)) {
        first(rest)
    } else if path == "/watch" {
        url.search_params().get("v")
    } else {
        None
    };
    id.filter(|id| !id.is_empty())
}

/// The same for every way to write the address of one picture or video.
pub fn canonicalize_media_url(url: &str) -> Option<Str> {
    let parsed = Url::new(url).ok()?;
    if let Some(id) = youtube_video_id(&parsed) {
        return Some(format!("youtube:{id}").into());
    }
    let href = parsed.href();
    Some(href.strip_suffix('/').map(str::to_owned).unwrap_or(href).into())
}

fn is_web_url(url: &str) -> bool {
    Url::new(url).is_ok_and(|url| matches!(url.protocol().as_str(), "http:" | "https:"))
}

/// The addresses in spoilers of the text that this preview belongs to; none: it is shown.
pub fn get_embed_spoiler_urls(embed: &Embed, content: &str) -> Vec<Str> {
    if !content.contains("||") {
        return Vec::new();
    }
    let mut links = parse_message_markdown_refs(content).links;
    links.retain(|link| !link.escaped && is_web_url(&link.url));
    let mut spoilered: Vec<Str> = Vec::new();
    for url in links.iter().filter(|link| link.in_spoiler).filter_map(|link| canonicalize_media_url(&link.url)) {
        if !spoilered.contains(&url) {
            spoilered.push(url);
        }
    }
    if spoilered.is_empty() {
        return Vec::new();
    }
    let provider = embed.provider.value().and_then(|provider| provider.url.value());
    let media = [&embed.image, &embed.thumbnail, &embed.video, &embed.audio];
    let media = media.into_iter().filter_map(|media| media.value());
    let media = media.flat_map(|media| [Some(&media.url), media.proxy_url.value()]);
    let matches: Vec<Str> = [embed.url.value(), provider]
        .into_iter()
        .chain(media)
        .flatten()
        .filter_map(|url| canonicalize_media_url(url))
        .filter(|url| spoilered.contains(url))
        .collect();
    if !matches.is_empty() || embed.r#type == RICH {
        return matches;
    }
    if links.iter().any(|link| !link.in_spoiler) { Vec::new() } else { spoilered }
}
