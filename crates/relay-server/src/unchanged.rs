//! Lets an app ask "has this changed?" for the answers it fetches every few
//! seconds. An unchanged answer costs a few bytes instead of the whole text:
//! over a slow relay the full one made every voice packet behind it wait.
//!
//! The answer is still worked out each time, so the request keeps its other
//! effects (access checks, keeping a voice lease alive).
use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};

/// Names the time an answer holds as `server_time`. It is no news, so the tag
/// leaves it out, and the app reads it here when the text is not sent.
pub(crate) const TIME: &str = "relay-time";

pub(crate) async fn answer(request: Request, next: Next) -> Response {
    let known = request.headers().get(header::IF_NONE_MATCH).cloned();
    let response = next.run(request).await;
    if response.status() != StatusCode::OK {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    // The body is one the handler just built in memory.
    let Ok(bytes) = to_bytes(body, usize::MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let mut hash = Sha256::new();
    match parts.headers.get(TIME).and_then(|time| time_in(&bytes, time)) {
        Some(at) => {
            hash.update(&bytes[..at.start]);
            hash.update(&bytes[at.end..]);
        }
        None => hash.update(&bytes),
    }
    let tag = format!("\"{:.32}\"", format!("{:x}", hash.finalize()));
    let tag = HeaderValue::from_str(&tag).expect("a hexadecimal tag");
    parts
        .headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("private, no-store"));
    parts.headers.insert(header::ETAG, tag.clone());
    if known.as_ref() == Some(&tag) {
        parts.status = StatusCode::NOT_MODIFIED;
        parts.headers.remove(header::CONTENT_LENGTH);
        parts.headers.remove(header::CONTENT_TYPE);
        return Response::from_parts(parts, Body::empty());
    }
    Response::from_parts(parts, Body::from(bytes))
}

/// Where the text says the time. Quotes inside a JSON string are escaped, so
/// nothing a person wrote can look like it.
fn time_in(bytes: &[u8], time: &HeaderValue) -> Option<std::ops::Range<usize>> {
    let field = [b"\"server_time\":", time.as_bytes()].concat();
    let start = bytes.windows(field.len()).position(|part| part == field)?;
    Some(start..start + field.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    async fn ask(app: &axum::Router, token: &str, known: Option<&str>) -> (StatusCode, Option<String>, usize) {
        let mut request = Request::builder()
            .uri("/api/bootstrap")
            .header("authorization", format!("Bearer {token}"));
        if let Some(known) = known {
            request = request.header("if-none-match", known);
        }
        let response = app.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        let status = response.status();
        let tag = response.headers().get("etag").map(|v| v.to_str().unwrap().to_owned());
        (status, tag, to_bytes(response.into_body(), usize::MAX).await.unwrap().len())
    }

    /// Every answer holds the server's time. That alone is no change.
    #[tokio::test]
    async fn a_later_second_is_not_a_change() {
        let temp = tempfile::tempdir().unwrap();
        let state = crate::AppState::open(temp.path(), "Quiet", 0).unwrap();
        let app = crate::router(state);
        let anna = crate::tests::signup(&app, "Anna", "").await;
        let (_, tag, _) = ask(&app, &anna.token, None).await;
        let tag = tag.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        let before = crate::now();
        let request = Request::builder()
            .uri("/api/bootstrap")
            .header("authorization", format!("Bearer {}", anna.token))
            .header("if-none-match", &tag);
        let response = app.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
        // The app reads the time here instead: calls ring by it.
        let time = response.headers().get(TIME).expect("the time now").to_str().unwrap();
        assert!((before..=crate::now()).contains(&time.parse().unwrap()));
    }

    #[tokio::test]
    async fn an_unchanged_answer_is_not_sent_again() {
        let temp = tempfile::tempdir().unwrap();
        let state = crate::AppState::open(temp.path(), "Quiet", 0).unwrap();
        let app = crate::router(state);
        let anna = crate::tests::signup(&app, "Anna", "").await;
        let (status, tag, length) = ask(&app, &anna.token, None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(length > 500);
        let tag = tag.expect("the answer says which version it is");
        assert_eq!(
            ask(&app, &anna.token, Some(&tag)).await,
            (StatusCode::NOT_MODIFIED, Some(tag.clone()), 0)
        );
        let (made, _) = crate::tests::request(
            &app,
            "POST",
            "/api/channels",
            Some(&anna.token),
            serde_json::json!({"name":"new-room","kind":"text"}),
        )
        .await;
        assert!(made.is_success(), "{made}");
        let (status, changed, length) = ask(&app, &anna.token, Some(&tag)).await;
        assert_eq!(status, StatusCode::OK);
        assert_ne!(changed.unwrap(), tag);
        assert!(length > 500);
        // A tag opens nothing by itself.
        assert_eq!(ask(&app, "wrong", Some(&tag)).await.0, StatusCode::UNAUTHORIZED);
    }
}
