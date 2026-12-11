//! Sorting what the page asks for: a file, the discovery document, an API
//! call, or media. Area modules match API calls with `Request::segments`.

use crate::{Request, Response};
use serde_json::Value;

pub const DISCOVERY_PATH: &str = "/.well-known/fluxer";
pub const API_PREFIX: &str = "/api";
pub const MEDIA_PREFIX: &str = "/media";
/// Emoji images and default avatars, served as files of the client folder.
pub const STATIC_PREFIX: &str = "/static";
pub const GATEWAY_PATH: &str = "/gateway";

/// What a URL on the page's origin is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Discovery,
    /// An API call with the `/api` and `/v<n>` prefix removed.
    Api(Request),
    /// Media served by the bridge; the request path starts after `/media`.
    Media(Request),
    /// A built file of the client, path relative to the build folder.
    Asset(String),
    /// Any other path: the client routes by path, so it gets `index.html`.
    Page,
}

/// `path_and_query` is everything after the origin, for example
/// `/api/v1/channels/5/messages?limit=50`.
pub fn classify(method: &str, path_and_query: &str, body: &[u8]) -> Target {
    let (path, query) = match path_and_query.split_once('?') {
        Some((path, query)) => (path, query),
        None => (path_and_query, ""),
    };
    let path = path.split('#').next().unwrap_or("");
    if path == DISCOVERY_PATH {
        return Target::Discovery;
    }
    if let Some(rest) = strip_prefix_segment(path, API_PREFIX) {
        let rest = strip_version(rest);
        return Target::Api(request(method, rest, query, body));
    }
    if let Some(rest) = strip_prefix_segment(path, MEDIA_PREFIX) {
        return Target::Media(request(method, rest, query, body));
    }
    match asset_path(path) {
        Some(asset) => Target::Asset(asset),
        None => Target::Page,
    }
}

/// The answer for an API call no area claimed. Logged once per route by the
/// wiring; the client treats a 404 as "not available" and carries on.
pub fn unknown_route(request: &Request) -> Response {
    Response::error(
        404,
        "UNKNOWN_ROUTE",
        &format!("Relay has no {} {}", request.method, request.path),
    )
}

/// A stable name for "this route", with ids replaced, for logging once.
pub fn route_shape(request: &Request) -> String {
    let mut shape = request.method.clone();
    for segment in request.segments() {
        shape.push('/');
        if !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit()) {
            shape.push_str(":id");
        } else {
            shape.push_str(segment);
        }
    }
    shape
}

fn request(method: &str, path: &str, query: &str, body: &[u8]) -> Request {
    let path = if path.is_empty() { "/" } else { path };
    Request {
        method: method.to_ascii_uppercase(),
        path: path.to_owned(),
        query: parse_query(query),
        body: serde_json::from_slice(body).unwrap_or(Value::Null),
        raw: body.to_vec(),
    }
}

/// `/api/x` with prefix `/api` gives `/x`; `/apix` does not match.
fn strip_prefix_segment<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(prefix)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

/// Removes a leading `/v<digits>` segment.
fn strip_version(path: &str) -> &str {
    let Some(rest) = path.strip_prefix("/v") else {
        return path;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let after = &rest[digits..];
    if digits > 0 && (after.is_empty() || after.starts_with('/')) {
        after
    } else {
        path
    }
}

/// A path names a built file when its last segment has an extension. The
/// result never contains `..`, a backslash or an empty segment, so it cannot
/// leave the build folder.
fn asset_path(path: &str) -> Option<String> {
    let decoded = percent_decode(path);
    let mut parts = Vec::new();
    for part in decoded.split('/') {
        if part.is_empty() {
            continue;
        }
        if part == "." || part == ".." || part.contains('\\') || part.contains(':') {
            return None;
        }
        parts.push(part);
    }
    let last = parts.last()?;
    let (stem, extension) = last.rsplit_once('.')?;
    if stem.is_empty() || extension.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (
                percent_decode(&key.replace('+', " ")),
                percent_decode(&value.replace('+', " ")),
            )
        })
        .collect()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(byte) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `index.html` of the built client with its serve-time placeholders filled
/// for a page on `origin`. Fluxer's own server does the same when it serves
/// the page.
pub fn page(html: &str, origin: &str, nonce: &str) -> String {
    html.replace("{{CSP_NONCE_PLACEHOLDER}}", nonce)
        .replace(
            "{{STATIC_CDN_ENDPOINT}}",
            &format!("{origin}{STATIC_PREFIX}"),
        )
        .replace("{{MEDIA_ENDPOINT}}", &format!("{origin}{MEDIA_PREFIX}"))
}

/// The `Content-Type` for a file of the built client, from its extension.
pub fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(target: Target) -> Request {
        match target {
            Target::Api(request) => request,
            other => panic!("expected an API call, got {other:?}"),
        }
    }

    #[test]
    fn api_calls_lose_their_prefix_and_version() {
        let request = api(classify(
            "get",
            "/api/v1/channels/5/messages?limit=50&before=9",
            b"",
        ));
        assert_eq!(request.method, "GET");
        assert_eq!(request.path, "/channels/5/messages");
        assert_eq!(request.query_value("limit"), Some("50"));
        assert_eq!(request.query_value("before"), Some("9"));
        assert_eq!(request.body, Value::Null);
        assert_eq!(
            api(classify("GET", "/api/users/@me", b"")).path,
            "/users/@me"
        );
        assert_eq!(api(classify("GET", "/api/v1", b"")).path, "/");
        assert_eq!(api(classify("GET", "/api/voice/x", b"")).path, "/voice/x");
    }

    #[test]
    fn json_bodies_are_parsed_and_other_bodies_kept_raw() {
        let request = api(classify("POST", "/api/v1/auth/login", br#"{"login":"a"}"#));
        assert_eq!(request.body["login"], "a");
        let request = api(classify("PUT", "/api/v1/uploads/1", &[0xff, 0x00, 0x10]));
        assert_eq!(request.body, Value::Null);
        assert_eq!(request.raw, vec![0xff, 0x00, 0x10]);
    }

    #[test]
    fn discovery_media_assets_and_pages_are_told_apart() {
        assert_eq!(
            classify("GET", "/.well-known/fluxer", b""),
            Target::Discovery
        );
        assert!(
            matches!(classify("GET", "/media/a/b.png?size=64", b""), Target::Media(r) if r.path == "/a/b.png")
        );
        assert_eq!(
            classify("GET", "/assets/app.3f.js", b""),
            Target::Asset("assets/app.3f.js".into())
        );
        assert_eq!(classify("GET", "/", b""), Target::Page);
        assert_eq!(classify("GET", "/channels/@me", b""), Target::Page);
        assert_eq!(classify("GET", "/channels/1/2", b""), Target::Page);
        assert_eq!(
            classify("GET", "/apiary.js", b""),
            Target::Asset("apiary.js".into())
        );
    }

    #[test]
    fn asset_paths_cannot_leave_the_build_folder() {
        for path in [
            "/../secret.txt",
            "/assets/../../secret.txt",
            "/assets/%2e%2e/secret.txt",
            "/assets/..%2fsecret.txt",
            "/c:/windows/win.ini",
            "/assets\\..\\secret.txt",
        ] {
            assert_eq!(classify("GET", path, b""), Target::Page, "{path}");
        }
    }

    #[test]
    fn unknown_routes_answer_404_in_fluxers_error_shape() {
        let request = api(classify("GET", "/api/v1/premium/state", b""));
        let response = unknown_route(&request);
        assert_eq!(response.status, 404);
        assert!(response.body["code"].is_string());
        assert!(response.body["message"].is_string());
    }

    #[test]
    fn route_shape_hides_ids_so_a_route_is_logged_once() {
        let a = api(classify("GET", "/api/v1/channels/123/messages/456", b""));
        let b = api(classify("GET", "/api/v1/channels/9/messages/8", b""));
        assert_eq!(route_shape(&a), "GET/channels/:id/messages/:id");
        assert_eq!(route_shape(&a), route_shape(&b));
    }

    #[test]
    fn broken_percent_escapes_do_not_panic() {
        for query in [
            "/api/v1/x?a=%",
            "/api/v1/x?a=%2",
            "/api/v1/x?%zz=1",
            "/api/v1/x?=&&",
        ] {
            let _ = classify("GET", query, b"");
        }
        assert_eq!(
            api(classify("GET", "/api/v1/x?q=a%20b+c", b"")).query_value("q"),
            Some("a b c")
        );
    }

    #[test]
    fn the_page_gets_its_placeholders_filled_for_the_origin() {
        let html = r#"<script nonce="{{CSP_NONCE_PLACEHOLDER}}"></script><link href="{{STATIC_CDN_ENDPOINT}}/web/favicon-32x32.png"><meta content="{{MEDIA_ENDPOINT}}">"#;
        let filled = page(html, "http://relay.localhost", "n1");
        assert_eq!(
            filled,
            r#"<script nonce="n1"></script><link href="http://relay.localhost/static/web/favicon-32x32.png"><meta content="http://relay.localhost/media">"#
        );
    }
}
