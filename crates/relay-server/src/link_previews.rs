//! Optional link previews made by the host, for open communities only.
//!
//! A member's app asks the host for a preview; the host fetches the page and
//! its picture, so the site sees the host's address and never a member's.
//! Only public internet addresses on the standard web ports are fetched, every
//! address is checked after DNS and again on each redirect, and the checked
//! address is the one connected to. Results live in memory for an hour and are
//! dropped when the owner turns previews off.
use super::*;
use relay_protocol::chat_features::{LinkPreview, MAX_PREVIEW_URL};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};

#[cfg(test)]
mod tests;

const PAGE_TTL_MS: u64 = 60 * 60 * 1000;
const FAILURE_TTL_MS: u64 = 5 * 60 * 1000;
const MAX_PAGES: usize = 512;
const MAX_IMAGES: usize = 256;
const MAX_HTML_BYTES: usize = 512 * 1024;
const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const MAX_REDIRECTS: usize = 4;
const PREVIEWS_PER_MINUTE: u32 = 20;
const THUMBNAIL_EDGE: u32 = 480;
const USER_AGENT: &str = "RelayLinkPreview/1 (self-hosted chat; fetches page metadata only)";

struct Image {
    bytes: Arc<Vec<u8>>,
    mime: &'static str,
    width: u32,
    height: u32,
}
#[derive(Default)]
struct Cache {
    pages: HashMap<String, (u64, Result<LinkPreview, &'static str>)>,
    images: HashMap<String, (u64, Arc<Image>)>,
}
fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}
fn fetches() -> Arc<tokio::sync::Semaphore> {
    static FETCHES: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
    FETCHES.get_or_init(|| Arc::new(tokio::sync::Semaphore::new(4))).clone()
}

/// Drops every cached page and picture.
pub(super) fn forget_all() {
    let mut cache = lock(cache());
    cache.pages.clear();
    cache.images.clear();
}

fn allow(user_id: &str) -> bool {
    static RATES: OnceLock<Mutex<HashMap<String, (u64, u32)>>> = OnceLock::new();
    let mut rates = lock(RATES.get_or_init(Default::default));
    let timestamp = now_ms();
    rates.retain(|_, (start, _)| timestamp.saturating_sub(*start) < 60_000);
    if rates.len() >= 10_000 && !rates.contains_key(user_id) {
        return false;
    }
    let entry = rates.entry(user_id.to_owned()).or_insert((timestamp, 0));
    entry.1 += 1;
    entry.1 <= PREVIEWS_PER_MINUTE
}

/// True only for addresses on the public internet.
pub(super) fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return public_v4(v4);
            }
            let s = v6.segments();
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link local
                || (s[0] & 0xffc0) == 0xfec0 // old site local
                || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
                || (s[0] == 0x0064 && s[1] == 0xff9b) // NAT64, may reach private IPv4
                || s[0] == 0x2002 // 6to4, may embed private IPv4
                || (s[0] == 0x2001 && s[1] == 0) // Teredo
                || s[..6] == [0; 6]) // IPv4-compatible and other reserved forms
        }
    }
}
fn public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    !(o[0] == 0
        || o[0] == 10
        || o[0] == 127
        || (o[0] == 100 && (64..128).contains(&o[1])) // carrier-grade NAT, Tailscale
        || (o[0] == 169 && o[1] == 254)
        || (o[0] == 172 && (16..32).contains(&o[1]))
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        || (o[0] == 192 && o[1] == 0 && o[2] == 2)
        || (o[0] == 192 && o[1] == 88 && o[2] == 99)
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 198 && (18..20).contains(&o[1]))
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113)
        || o[0] >= 224)
}

/// Checks the address form before any lookup.
pub(super) fn acceptable_url(raw: &str) -> Option<url::Url> {
    if raw.is_empty() || raw.len() > MAX_PREVIEW_URL {
        return None;
    }
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || !matches!(url.port_or_known_default(), Some(80 | 443))
    {
        return None;
    }
    match url.host()? {
        url::Host::Domain(domain) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            if !domain.contains('.')
                || domain.ends_with(".local")
                || domain.ends_with(".localhost")
                || domain.ends_with(".internal")
                || domain.ends_with(".lan")
                || domain.ends_with(".home.arpa")
                || domain.ends_with(".ts.net")
            {
                return None;
            }
        }
        url::Host::Ipv4(ip) if !public_v4(ip) => return None,
        url::Host::Ipv6(ip) if !public_ip(IpAddr::V6(ip)) => return None,
        _ => {}
    }
    Some(url)
}

async fn checked_address(url: &url::Url) -> Result<Option<(String, SocketAddr)>, &'static str> {
    let port = url.port_or_known_default().ok_or("Unsupported address")?;
    match url.host().ok_or("Unsupported address")? {
        url::Host::Domain(domain) => {
            let addresses: Vec<SocketAddr> = tokio::time::timeout(
                Duration::from_secs(3),
                tokio::net::lookup_host((domain, port)),
            )
            .await
            .map_err(|_| "The site's name did not resolve in time")?
            .map_err(|_| "The site's name did not resolve")?
            .collect();
            // Refuse a name that points anywhere private, even partly.
            if addresses.is_empty() || addresses.iter().any(|a| !public_ip(a.ip())) {
                return Err("That site is not on the public internet");
            }
            Ok(Some((domain.to_owned(), addresses[0])))
        }
        url::Host::Ipv4(ip) if public_v4(ip) => Ok(None),
        url::Host::Ipv6(ip) if public_ip(IpAddr::V6(ip)) => Ok(None),
        _ => Err("That site is not on the public internet"),
    }
}

struct Fetched {
    url: url::Url,
    mime: String,
    bytes: Vec<u8>,
}

/// GET with address checks on every hop. HTML is cut at its limit; pictures over theirs fail.
async fn fetch(start: url::Url, accept: &str, limit: usize, cut: bool) -> Result<Fetched, &'static str> {
    let mut url = start;
    for _ in 0..=MAX_REDIRECTS {
        let url_ok = acceptable_url(url.as_str()).ok_or("That address cannot be previewed")?;
        let pinned = checked_address(&url_ok).await?;
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(8))
            .user_agent(USER_AGENT);
        if let Some((domain, address)) = &pinned {
            builder = builder.resolve(domain, *address);
        }
        let client = builder.build().map_err(|_| "The preview client could not start")?;
        let mut response = client
            .get(url_ok.clone())
            .header(header::ACCEPT, accept)
            .send()
            .await
            .map_err(|_| "The site did not answer")?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or("The site sent a broken redirect")?;
            url = url_ok.join(location).map_err(|_| "The site sent a broken redirect")?;
            continue;
        }
        if !response.status().is_success() {
            return Err("The site refused the request");
        }
        if response.content_length().is_some_and(|n| n > limit as u64) && !cut {
            return Err("The file is too large to preview");
        }
        let mime = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| "The site stopped answering")? {
            if bytes.len() + chunk.len() > limit {
                if !cut {
                    return Err("The file is too large to preview");
                }
                bytes.extend_from_slice(&chunk[..limit - bytes.len()]);
                break;
            }
            bytes.extend_from_slice(&chunk);
        }
        return Ok(Fetched { url: url_ok, mime, bytes });
    }
    Err("The site redirected too many times")
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.as_bytes().iter().take(12).position(|&b| b == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn clean(text: &str, max_chars: usize) -> String {
    let text = decode_entities(text);
    let mut out = String::new();
    let mut count = 0;
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
        count += 1;
        if count >= max_chars {
            out.push('…');
            break;
        }
    }
    out
}

/// Reads attributes of one tag body (`meta property="og:title" content="…"`).
fn attributes(tag: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'/' {
            i += 1;
        }
        let name = tag[start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let value = if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let value = &tag[start..i];
                i += 1;
                value
            } else {
                let start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                &tag[start..i]
            };
            if !name.is_empty() {
                found.entry(name).or_insert_with(|| value.to_owned());
            }
        } else if !name.is_empty() {
            found.entry(name).or_insert_with(String::new);
        } else {
            i += 1;
        }
    }
    found
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct PageMeta {
    pub title: String,
    pub description: String,
    pub site_name: String,
    pub image: Option<String>,
}

/// Reads Open Graph, Twitter card and plain HTML metadata from the head of a page.
pub(super) fn page_meta(html: &str) -> PageMeta {
    let lower = html.to_ascii_lowercase();
    let mut values: HashMap<String, String> = HashMap::new();
    let mut at = 0;
    while let Some(found) = lower[at..].find("<meta") {
        let start = at + found + 5;
        let Some(end) = lower[start..].find('>') else { break };
        let tag = attributes(&html[start..start + end]);
        let key = tag.get("property").or_else(|| tag.get("name")).map(|k| k.to_ascii_lowercase());
        if let (Some(key), Some(content)) = (key, tag.get("content")) {
            values.entry(key).or_insert_with(|| content.clone());
        }
        at = start + end;
    }
    let title_tag = lower.find("<title").and_then(|start| {
        let open = start + lower[start..].find('>')? + 1;
        let close = open + lower[open..].find("</title")?;
        Some(html[open..close].to_owned())
    });
    let pick = |keys: &[&str]| keys.iter().find_map(|k| values.get(*k).filter(|v| !v.trim().is_empty()).cloned());
    PageMeta {
        title: clean(&pick(&["og:title", "twitter:title"]).or(title_tag).unwrap_or_default(), 200),
        description: clean(&pick(&["og:description", "twitter:description", "description"]).unwrap_or_default(), 400),
        site_name: clean(&pick(&["og:site_name", "application-name"]).unwrap_or_default(), 100),
        image: pick(&["og:image:secure_url", "og:image", "og:image:url", "twitter:image", "twitter:image:src"]),
    }
}

fn image_id(url: &url::Url) -> String {
    format!("{:x}", Sha256::digest(url.as_str().as_bytes()))[..32].to_owned()
}

/// Shrinks a picture to a thumbnail and re-encodes it, so only clean pixels reach members.
pub(super) fn thumbnail(bytes: &[u8]) -> Result<(Vec<u8>, &'static str, u32, u32), &'static str> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Unsupported picture")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let picture = reader.decode().map_err(|_| "Unsupported picture")?;
    let picture = if picture.width() > THUMBNAIL_EDGE || picture.height() > THUMBNAIL_EDGE {
        picture.thumbnail(THUMBNAIL_EDGE, THUMBNAIL_EDGE)
    } else {
        picture
    };
    let (width, height) = (picture.width(), picture.height());
    let mut out = std::io::Cursor::new(Vec::new());
    if picture.color().has_alpha() {
        picture
            .write_to(&mut out, image::ImageFormat::Png)
            .map_err(|_| "The picture could not be prepared")?;
        Ok((out.into_inner(), "image/png", width, height))
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
            .encode_image(&picture.to_rgb8())
            .map_err(|_| "The picture could not be prepared")?;
        Ok((out.into_inner(), "image/jpeg", width, height))
    }
}

async fn fetch_image(url: url::Url) -> Result<(String, Arc<Image>), &'static str> {
    let id = image_id(&url);
    if let Some((_, image)) = lock(cache()).images.get(&id) {
        return Ok((id, image.clone()));
    }
    let fetched = fetch(url, "image/avif,image/webp,image/png,image/jpeg;q=0.9,*/*;q=0.1", MAX_IMAGE_BYTES, false).await?;
    let (bytes, mime, width, height) = tokio::task::spawn_blocking(move || thumbnail(&fetched.bytes))
        .await
        .map_err(|_| "The picture could not be prepared")??;
    let image = Arc::new(Image { bytes: Arc::new(bytes), mime, width, height });
    let mut cache = lock(cache());
    if cache.images.len() >= MAX_IMAGES {
        let oldest = cache.images.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone());
        if let Some(oldest) = oldest {
            cache.images.remove(&oldest);
        }
    }
    cache.images.insert(id.clone(), (now_ms(), image.clone()));
    Ok((id, image))
}

async fn build_preview(url: url::Url) -> Result<LinkPreview, &'static str> {
    let page = fetch(url.clone(), "text/html,application/xhtml+xml;q=0.9,image/*;q=0.5", MAX_HTML_BYTES, true).await?;
    let mut preview = LinkPreview {
        url: url.to_string(),
        site_name: page.url.host_str().unwrap_or_default().trim_start_matches("www.").to_owned(),
        ..Default::default()
    };
    let image_source = if page.mime.starts_with("image/") {
        preview.title = clean(
            page.url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("Picture"),
            200,
        );
        Some(page.url.clone())
    } else if matches!(page.mime.as_str(), "text/html" | "application/xhtml+xml" | "") {
        let meta = page_meta(&String::from_utf8_lossy(&page.bytes));
        preview.title = meta.title;
        preview.description = meta.description;
        if !meta.site_name.is_empty() {
            preview.site_name = meta.site_name;
        }
        meta.image.and_then(|src| page.url.join(src.trim()).ok())
    } else {
        return Err("That address is not a web page");
    };
    if preview.title.is_empty() && preview.description.is_empty() && image_source.is_none() {
        return Err("The page has no preview");
    }
    if let Some(source) = image_source {
        // A preview without its picture is still useful.
        if let Ok((id, image)) = fetch_image(source).await {
            preview.image_url = Some(format!("/api/link-preview/image/{id}"));
            preview.image_width = Some(image.width);
            preview.image_height = Some(image.height);
        }
    }
    Ok(preview)
}

#[derive(Deserialize)]
pub(super) struct PreviewQuery {
    url: String,
}

fn require_enabled(state: &AppState, user_id: &str) -> ApiResult<()> {
    let db = lock(&state.0.db);
    active_user(&db, user_id)?;
    if !chat_features::current(state, &db)?.link_previews() {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "Link previews are turned off for this community"));
    }
    Ok(())
}

pub(super) async fn preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(input): Query<PreviewQuery>,
) -> ApiResult<Json<LinkPreview>> {
    let auth = state.auth(&headers)?;
    require_enabled(&state, &auth.user.id)?;
    let url = acceptable_url(&input.url).ok_or_else(|| bad("That address cannot be previewed"))?;
    let key = url.to_string();
    let cached = {
        let mut cache = lock(cache());
        let timestamp = now_ms();
        cache.pages.retain(|_, (expires, _)| *expires > timestamp);
        cache.pages.get(&key).map(|(_, result)| result.clone())
    };
    let result = match cached {
        Some(result) => result,
        None => {
            if !allow(&auth.user.id) {
                return Err(ApiError::cooldown("preview_rate", "Too many link previews. Wait a moment", 5_000, None));
            }
            let _permit = tokio::time::timeout(Duration::from_secs(5), fetches().acquire_owned())
                .await
                .map_err(|_| ApiError::new(StatusCode::TOO_MANY_REQUESTS, "Link previews are busy. Try again shortly"))?
                .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "Link previews are unavailable"))?;
            let result = tokio::time::timeout(Duration::from_secs(15), build_preview(url))
                .await
                .unwrap_or_else(|_| Err("The site took too long"));
            let mut cache = lock(cache());
            if cache.pages.len() >= MAX_PAGES {
                let oldest = cache.pages.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone());
                if let Some(oldest) = oldest {
                    cache.pages.remove(&oldest);
                }
            }
            let ttl = if result.is_ok() { PAGE_TTL_MS } else { FAILURE_TTL_MS };
            cache.pages.insert(key, (now_ms() + ttl, result.clone()));
            result
        }
    };
    result
        .map(Json)
        .map_err(|message| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, message))
}

pub(super) async fn image(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let auth = state.auth(&headers)?;
    require_enabled(&state, &auth.user.id)?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(missing());
    }
    let image = lock(cache()).images.get(&id).map(|(_, image)| image.clone()).ok_or_else(missing)?;
    Ok((
        [
            (header::CONTENT_TYPE, image.mime),
            (header::CACHE_CONTROL, "private, max-age=3600"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        image.bytes.as_ref().clone(),
    )
        .into_response())
}
