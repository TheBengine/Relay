//! Online GIF search through the community server.
//!
//! When the host sets `RELAY_GIPHY_API_KEY`, signed-in members can search GIPHY
//! through the server instead of from their own PC. The key stays on the host,
//! members do not need a key of their own, and GIPHY sees the host's address
//! rather than every member's. Responses keep only the fields the app shows.
use super::*;
use axum::extract::Query;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Duration;

const PAGE_LIMIT: u64 = 20;
const MAX_IDS: usize = 50;
const MAX_QUERY_CHARS: usize = 100;
const MAX_OFFSET: u64 = 4999;
const MAX_JSON_BYTES: usize = 2 * 1024 * 1024;
const MAX_MEDIA_BYTES: usize = 8 * 1024 * 1024;
const IMAGE_SIZES: [&str; 3] = ["fixed_width_small_still", "fixed_width", "fixed_width_small"];

#[derive(Clone, Debug)]
pub struct GifProxy {
    key: String,
    api_base: String,
}

impl GifProxy {
    pub fn new(key: impl Into<String>) -> Option<Self> {
        let key = key.into().trim().to_owned();
        (!key.is_empty()).then(|| Self {
            key,
            api_base: "https://api.giphy.com".into(),
        })
    }
    pub fn from_env() -> Option<Self> {
        std::env::var("RELAY_GIPHY_API_KEY").ok().and_then(Self::new)
    }
    #[cfg(test)]
    pub(crate) fn with_api_base(mut self, base: impl Into<String>) -> Self {
        self.api_base = base.into();
        self
    }
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .connect_timeout(Duration::from_secs(3))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("GIF HTTP client")
    })
}

fn unavailable() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "This server does not offer online GIFs",
    )
}
fn upstream() -> ApiError {
    ApiError::new(StatusCode::BAD_GATEWAY, "GIPHY could not complete this request")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// GIPHY's media hosts. A media address is only fetched on one of these.
const MEDIA_HOSTS: [&str; 7] = [
    "media.giphy.com",
    "media0.giphy.com",
    "media1.giphy.com",
    "media2.giphy.com",
    "media3.giphy.com",
    "media4.giphy.com",
    "i.giphy.com",
];

/// Rebuild a GIPHY media address from checked parts: one of `MEDIA_HOSTS`,
/// https, no credentials, port or query, and a `/media/...` path of plain
/// segments. The request never uses the caller's string itself.
pub(crate) fn media_target(value: &str) -> Option<String> {
    let url = url::Url::parse(value).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let given = url.host_str()?;
    let host = MEDIA_HOSTS.iter().find(|known| **known == given)?;
    let segments: Vec<&str> = url.path_segments()?.collect();
    if !(3..=4).contains(&segments.len()) || segments[0] != "media" {
        return None;
    }
    let plain = |segment: &&str| {
        (1..=200).contains(&segment.len())
            && !segment.starts_with('.')
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    if !segments.iter().all(plain) {
        return None;
    }
    Some(format!("https://{host}/{}", segments.join("/")))
}

pub(crate) fn valid_media(value: &str) -> bool {
    media_target(value).is_some()
}

/// One GIF reduced to the fields the app reads, or None if anything is off.
fn clean_gif(proxy: &GifProxy, value: &Value) -> Option<Value> {
    let id = value["id"].as_str().filter(|id| valid_id(id))?;
    let mut images = serde_json::Map::new();
    for size in IMAGE_SIZES {
        if let Some(url) = value["images"][size]["url"].as_str() {
            if !allowed_media(proxy, url) {
                return None;
            }
            images.insert(size.into(), json!({ "url": url }));
        }
    }
    if !images.contains_key("fixed_width") || !images.contains_key("fixed_width_small_still") {
        return None;
    }
    let title: String = value["title"].as_str().unwrap_or("GIF").chars().take(200).collect();
    Some(json!({ "id": id, "title": title, "images": images }))
}

/// A GIPHY page in the same shape GIPHY uses, so the app parses both alike.
pub(crate) fn clean_page(proxy: &GifProxy, value: &Value) -> Option<Value> {
    let rows = value["data"].as_array()?;
    let data: Vec<Value> = rows.iter().take(MAX_IDS).filter_map(|gif| clean_gif(proxy, gif)).collect();
    Some(json!({
        "data": data,
        "pagination": {
            "offset": value["pagination"]["offset"].as_u64().unwrap_or(0),
            "total_count": value["pagination"]["total_count"].as_u64().unwrap_or(0),
        }
    }))
}

async fn fetch_json(url: String, params: Vec<(&'static str, String)>) -> ApiResult<Value> {
    let response = client()
        .get(url)
        .query(&params)
        .send()
        .await
        .map_err(|_| upstream())?;
    match response.status().as_u16() {
        200 => {}
        404 => return Err(missing()),
        429 => {
            return Err(ApiError::cooldown(
                "gif_rate_limited",
                "The GIF search limit has been reached. Try again later.",
                30_000,
                None,
            ))
        }
        _ => return Err(upstream()),
    }
    let bytes = read_capped(response, MAX_JSON_BYTES).await?;
    serde_json::from_slice(&bytes).map_err(|_| upstream())
}

async fn read_capped(mut response: reqwest::Response, max: usize) -> ApiResult<Vec<u8>> {
    if response.content_length().is_some_and(|n| n > max as u64) {
        return Err(upstream());
    }
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| upstream())? {
        if out.len() + chunk.len() > max {
            return Err(upstream());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

fn proxy(state: &AppState, headers: &HeaderMap) -> ApiResult<GifProxy> {
    state.auth(headers)?;
    state.0.config.gifs.clone().ok_or_else(unavailable)
}

#[derive(Deserialize)]
pub struct BrowseQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    offset: u64,
    /// Comma-separated GIF ids (favorites). When given, `q` is ignored.
    ids: Option<String>,
}

/// GET /api/gifs: trending, search (`q`) or specific ids (`ids`).
pub async fn browse(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<BrowseQuery>,
) -> ApiResult<Json<Value>> {
    let proxy = proxy(&state, &headers)?;
    let q: String = query.q.trim().chars().take(MAX_QUERY_CHARS).collect();
    let mut params = vec![
        ("api_key", proxy.key.clone()),
        ("limit", PAGE_LIMIT.to_string()),
        ("offset", query.offset.min(MAX_OFFSET).to_string()),
        ("rating", "pg-13".into()),
    ];
    let path = if let Some(ids) = query.ids {
        let ids: Vec<&str> = ids.split(',').filter(|id| !id.is_empty()).collect();
        if ids.len() > MAX_IDS || ids.iter().any(|id| !valid_id(id)) {
            return Err(bad("Invalid GIF list"));
        }
        if ids.is_empty() {
            return Ok(Json(json!({"data": [], "pagination": {"offset": 0, "total_count": 0}})));
        }
        params.push(("ids", ids.join(",")));
        "/v1/gifs"
    } else if q.is_empty() {
        "/v1/gifs/trending"
    } else {
        params.push(("q", q));
        "/v1/gifs/search"
    };
    let value = fetch_json(format!("{}{path}", proxy.api_base), params).await?;
    clean_page(&proxy, &value).map(Json).ok_or_else(upstream)
}

/// GET /api/gifs/{id}: one GIF, for showing a GIF link in a message.
pub async fn by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let proxy = proxy(&state, &headers)?;
    if !valid_id(&id) {
        return Err(bad("Invalid GIF link"));
    }
    let value = fetch_json(
        format!("{}/v1/gifs/{id}", proxy.api_base),
        vec![("api_key", proxy.key.clone())],
    )
    .await?;
    clean_gif(&proxy, &value["data"])
        .map(|gif| Json(json!({ "data": gif })))
        .ok_or_else(upstream)
}

#[derive(Deserialize)]
pub struct MediaQuery {
    url: String,
}

/// GET /api/gifs/media?url=…: the image bytes of a GIPHY media address.
pub async fn media(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MediaQuery>,
) -> ApiResult<Response> {
    let proxy = proxy(&state, &headers)?;
    let target = media_target(&query.url)
        .or_else(|| test_media(&proxy, &query.url).then(|| query.url.clone()))
        .ok_or_else(|| bad("Invalid GIF address"))?;
    let response = client().get(target).send().await.map_err(|_| upstream())?;
    if response.status().as_u16() == 404 {
        return Err(missing());
    }
    if !response.status().is_success() {
        return Err(upstream());
    }
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .filter(|v| matches!(*v, "image/gif" | "image/webp" | "image/png" | "image/jpeg"))
        .unwrap_or("application/octet-stream")
        .to_owned();
    let bytes = read_capped(response, MAX_MEDIA_BYTES).await?;
    let mut out = Body::from(bytes).into_response();
    let headers = out.headers_mut();
    if let Ok(value) = axum::http::HeaderValue::from_str(&content_type) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("private, max-age=86400"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    Ok(out)
}

/// Tests point the proxy at a loopback fixture; production never accepts this.
fn allowed_media(proxy: &GifProxy, url: &str) -> bool {
    valid_media(url) || test_media(proxy, url)
}
fn test_media(proxy: &GifProxy, url: &str) -> bool {
    cfg!(test) && proxy.api_base.starts_with("http://127.0.0.1:") && url.starts_with(&proxy.api_base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{new_invite, request, signup};
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn giphy_gif(id: &str, host: &str) -> Value {
        json!({
            "id": id,
            "title": "Cat",
            "username": "dropped",
            "images": {
                "fixed_width": {"url": format!("{host}/media/{id}/200w.gif"), "size": "1"},
                "fixed_width_small": {"url": format!("{host}/media/{id}/100w.gif")},
                "fixed_width_small_still": {"url": format!("{host}/media/{id}/100w_s.gif")},
                "original": {"url": format!("{host}/media/{id}/giphy.gif")}
            }
        })
    }

    #[test]
    fn pages_keep_only_valid_gifs_and_needed_fields() {
        let page = json!({
            "data": [
                giphy_gif("abc123", "https://media1.giphy.com"),
                giphy_gif("bad-id!", "https://media1.giphy.com"),
                giphy_gif("evil1", "https://evil.example"),
                giphy_gif("plain", "http://media1.giphy.com"),
            ],
            "pagination": {"offset": 20, "total_count": 300, "count": 4},
            "meta": {"status": 200}
        });
        let clean = clean_page(&GifProxy::new("k").unwrap(), &page).unwrap();
        let data = clean["data"].as_array().unwrap();
        assert_eq!(data.len(), 1);
        assert_eq!(data[0]["id"], "abc123");
        assert!(data[0].get("username").is_none());
        assert!(data[0]["images"].get("original").is_none());
        assert_eq!(clean["pagination"], json!({"offset": 20, "total_count": 300}));
        assert!(clean.get("meta").is_none());
    }

    #[test]
    fn media_addresses_must_be_https_giphy() {
        assert!(valid_media("https://media3.giphy.com/media/x/200w.gif"));
        assert!(!valid_media("http://media3.giphy.com/media/x/200w.gif"));
        assert!(!valid_media("https://giphy.com.evil.example/media/x/200w.gif"));
        assert!(!valid_media("https://user@media3.giphy.com/x.gif"));
        assert!(!valid_media("https://media3.giphy.com:8443/x.gif"));
        assert!(!valid_media("file:///etc/passwd"));
        assert!(!valid_media("https://evil.giphy.com/media/x/200w.gif"));
        assert!(!valid_media("https://media3.giphy.com/admin/x/200w.gif"));
        assert!(!valid_media("https://media3.giphy.com/media/../x/200w.gif"));
        assert_eq!(
            media_target("https://media2.giphy.com/media/v1.Y2lk/abc123/200w.gif?cid=1&ct=g").as_deref(),
            Some("https://media2.giphy.com/media/v1.Y2lk/abc123/200w.gif")
        );
    }

    /// A loopback stand-in for GIPHY that records the query strings it saw.
    async fn fake_giphy() -> (String, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let host = base.clone();
        let log = seen.clone();
        let app = Router::new()
            .route(
                "/v1/gifs/{*rest}",
                get(move |uri: axum::http::Uri| {
                    let host = host.clone();
                    let log = log.clone();
                    async move {
                        log.lock().unwrap().push(uri.to_string());
                        if uri.path() == "/v1/gifs/abc123" {
                            Json(json!({"data": giphy_gif("abc123", &host)}))
                        } else {
                            Json(json!({
                                "data": [giphy_gif("abc123", &host)],
                                "pagination": {"offset": 0, "total_count": 1}
                            }))
                        }
                    }
                }),
            )
            .route(
                "/media/{id}/{file}",
                get(|| async { ([(header::CONTENT_TYPE, "image/gif")], b"GIF89a-test".to_vec()) }),
            );
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (base, seen)
    }

    fn app_with_gifs(temp: &std::path::Path, base: Option<&str>) -> Router {
        let config = ServerConfig {
            gifs: base.map(|b| GifProxy::new("test-key").unwrap().with_api_base(b)),
            ..Default::default()
        };
        router(AppState::open_with_config(temp, "gifs", 0, config).unwrap())
    }

    #[tokio::test]
    async fn members_search_through_the_server_and_the_key_stays_there() {
        let temp = tempfile::tempdir().unwrap();
        let (base, seen) = fake_giphy().await;
        let app = app_with_gifs(temp.path(), Some(&base));
        let admin = signup(&app, "Admin", "").await;
        let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;

        let (status, health) = request(&app, "GET", "/api/health", None, Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(health["gif_proxy"], true);

        let (status, _) = request(&app, "GET", "/api/gifs?q=cats", None, Value::Null).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "signed-in members only");

        let (status, page) =
            request(&app, "GET", "/api/gifs?q=cats&offset=20", Some(&member.token), Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert_eq!(page["data"][0]["id"], "abc123");
        assert!(!page.to_string().contains("test-key"));
        let first = seen.lock().unwrap()[0].clone();
        assert!(first.starts_with("/v1/gifs/search?"), "{first}");
        assert!(first.contains("api_key=test-key") && first.contains("q=cats") && first.contains("offset=20"));

        let (status, _) =
            request(&app, "GET", "/api/gifs?ids=abc123,bad!", Some(&member.token), Value::Null).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (status, one) = request(&app, "GET", "/api/gifs/abc123", Some(&member.token), Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{one}");
        assert_eq!(one["data"]["id"], "abc123");

        let media_url = format!("{base}/media/abc123/200w.gif");
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/gifs/media?url={}", urlencode(&media_url)))
                    .header(header::AUTHORIZATION, format!("Bearer {}", member.token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/gif");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&body[..], b"GIF89a-test");

        let (status, _) = request(
            &app,
            "GET",
            "/api/gifs/media?url=https%3A%2F%2Fevil.example%2Fx.gif",
            Some(&member.token),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "no open proxy");
    }

    #[tokio::test]
    async fn servers_without_a_key_say_so() {
        let temp = tempfile::tempdir().unwrap();
        let app = app_with_gifs(temp.path(), None);
        let admin = signup(&app, "Admin", "").await;
        let (_, health) = request(&app, "GET", "/api/health", None, Value::Null).await;
        assert_eq!(health["gif_proxy"], false);
        let (status, _) = request(&app, "GET", "/api/gifs", Some(&admin.token), Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    fn urlencode(value: &str) -> String {
        url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
    }
}
