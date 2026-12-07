use super::*;
use crate::chat_features::tests::{community, set_open};
use crate::tests::request;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn hook(app: &Router, path: &str, headers: &[(&str, &str)], body: &str) -> (StatusCode, Value) {
    let mut builder = axum::http::Request::builder().method("POST").uri(path);
    if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("content-type")) {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(builder.body(axum::body::Body::from(body.to_owned())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = http_body_util::BodyExt::collect(response.into_body()).await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn history(app: &Router, token: &str, channel: &str) -> Vec<Value> {
    let (_, page) = request(app, "GET", &format!("/api/history?channel_id={channel}"), Some(token), Value::Null).await;
    page["messages"].as_array().unwrap().clone()
}

#[tokio::test]
async fn webhooks_post_into_open_channels_only_with_their_secret() {
    let f = community().await;
    let create = json!({"channel_id":f.general,"name":"Uptime"});
    let (status, body) = request(&f.app, "POST", "/api/webhooks", Some(&f.admin.token), create.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT, "protected communities refuse webhooks: {body}");
    set_open(&f.app, &f.admin).await;
    assert_eq!(
        request(&f.app, "POST", "/api/webhooks", Some(&f.member.token), create.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&f.app, "POST", "/api/webhooks", Some(&f.admin.token), json!({"channel_id":f.general,"name":"  "}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let (status, made) = request(&f.app, "POST", "/api/webhooks", Some(&f.admin.token), create).await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let path = made["path"].as_str().unwrap().to_owned();
    let id = made["webhook"]["id"].as_str().unwrap().to_owned();
    assert!(path.starts_with("/api/hooks/"));
    assert_eq!(made["token"].as_str().unwrap().len() >= 32, true);

    // Plain JSON, no session.
    let (status, posted) = hook(&f.app, &format!("{path}?wait=true"), &[], r#"{"content":"Site is down"}"#).await;
    assert_eq!(status, StatusCode::OK, "{posted}");
    assert_eq!(posted["author"]["role"], "webhook");
    assert_eq!(posted["author"]["profile"]["display_name"], "Uptime");
    let messages = history(&f.app, &f.member.token, &f.general).await;
    assert_eq!(messages.last().unwrap()["content"], "Site is down");

    // Slack style, with an attachment folded into text.
    let slack = r#"{"text":"Deploy finished","attachments":[{"title":"web-1","text":"All green","fields":[{"title":"Time","value":"3 min"}]}]}"#;
    assert_eq!(hook(&f.app, &format!("{path}/slack"), &[], slack).await.0, StatusCode::NO_CONTENT);
    let messages = history(&f.app, &f.member.token, &f.general).await;
    assert_eq!(messages.last().unwrap()["content"], "Deploy finished\n\nweb-1\nAll green\nTime: 3 min");

    // Wrong secrets and unknown formats look like nothing is there.
    let wrong = format!("/api/hooks/{id}/{}", "0".repeat(43));
    assert_eq!(hook(&f.app, &wrong, &[], r#"{"content":"x"}"#).await.0, StatusCode::NOT_FOUND);
    assert_eq!(hook(&f.app, &format!("{path}/teams"), &[], r#"{"content":"x"}"#).await.0, StatusCode::NOT_FOUND);
    assert_eq!(hook(&f.app, &path, &[], r#"{"content":"   "}"#).await.0, StatusCode::NO_CONTENT);
    assert_eq!(hook(&f.app, &path, &[], "not json").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        hook(&f.app, &path, &[], r#"{"content":"relay-e2ee:v1:fake"}"#).await.0,
        StatusCode::BAD_REQUEST
    );

    // A new secret retires the old address.
    let (status, renewed) =
        request(&f.app, "POST", &format!("/api/webhooks/{id}/token"), Some(&f.admin.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(hook(&f.app, &path, &[], r#"{"content":"old"}"#).await.0, StatusCode::NOT_FOUND);
    let path = renewed["path"].as_str().unwrap().to_owned();
    assert_eq!(hook(&f.app, &path, &[], r#"{"content":"new"}"#).await.0, StatusCode::NO_CONTENT);

    // Renaming changes the name shown; listing never shows secrets.
    let (status, edited) =
        request(&f.app, "PATCH", &format!("/api/webhooks/{id}"), Some(&f.admin.token), json!({"name":"Status"})).await;
    assert_eq!(status, StatusCode::OK, "{edited}");
    let (_, listed) = request(&f.app, "GET", "/api/webhooks", Some(&f.admin.token), Value::Null).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert!(listed[0].get("token").is_none());
    assert!(listed[0]["last_used_at"].is_string());
    assert_eq!(
        request(&f.app, "GET", "/api/webhooks", Some(&f.member.token), Value::Null).await.0,
        StatusCode::FORBIDDEN
    );

    // The webhook account cannot sign in and is not a member.
    let username = {
        let messages = history(&f.app, &f.member.token, &f.general).await;
        messages.last().unwrap()["author"]["username"].as_str().unwrap().to_owned()
    };
    assert_eq!(
        request(&f.app, "POST", "/api/login", None, json!({"username":username,"password":NO_PASSWORD})).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (_, bootstrap) = request(&f.app, "GET", "/api/bootstrap", Some(&f.member.token), Value::Null).await;
    assert!(!bootstrap["members"].as_array().unwrap().iter().any(|m| m["username"] == username.as_str()));

    // Deleting keeps earlier messages and stops the address.
    assert_eq!(
        request(&f.app, "DELETE", &format!("/api/webhooks/{id}"), Some(&f.admin.token), Value::Null).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(hook(&f.app, &path, &[], r#"{"content":"gone"}"#).await.0, StatusCode::NOT_FOUND);
    assert_eq!(history(&f.app, &f.member.token, &f.general).await.len(), 3);
}

#[tokio::test]
async fn github_deliveries_become_short_messages() {
    let f = community().await;
    set_open(&f.app, &f.admin).await;
    let (_, made) = request(
        &f.app,
        "POST",
        "/api/webhooks",
        Some(&f.admin.token),
        json!({"channel_id":f.general,"name":"GitHub"}),
    )
    .await;
    let path = format!("{}/github", made["path"].as_str().unwrap());
    assert_eq!(
        hook(&f.app, &path, &[("x-github-event", "ping")], r#"{"zen":"Keep it simple"}"#).await.0,
        StatusCode::NO_CONTENT
    );
    let push = json!({
        "ref":"refs/heads/main",
        "compare":"https://github.com/o/r/compare/a...b",
        "repository":{"full_name":"o/r"},
        "pusher":{"name":"ben"},
        "sender":{"login":"ben"},
        "commits":[{"id":"0123456789abcdef","message":"Fix the thing\n\nLonger text"},{"id":"fedcba9876543210","message":"Add tests"}]
    });
    let form = format!("payload={}", url::form_urlencoded::byte_serialize(push.to_string().as_bytes()).collect::<String>());
    assert_eq!(
        hook(
            &f.app,
            &path,
            &[("x-github-event", "push"), ("content-type", "application/x-www-form-urlencoded")],
            &form
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    let messages = history(&f.app, &f.admin.token, &f.general).await;
    assert_eq!(
        messages.last().unwrap()["content"],
        "ben pushed 2 commits to main in o/r\n• 0123456 Fix the thing\n• fedcba9 Add tests\nhttps://github.com/o/r/compare/a...b"
    );
}

#[test]
fn github_events_are_worded_plainly() {
    let pr = json!({"action":"closed","sender":{"login":"ana"},"repository":{"full_name":"o/r"},
        "pull_request":{"number":7,"title":"Speed up","merged":true,"html_url":"https://github.com/o/r/pull/7"}});
    assert_eq!(
        github_message("pull_request", &pr).unwrap(),
        "ana merged pull request #7 in o/r: Speed up\nhttps://github.com/o/r/pull/7"
    );
    let run = json!({"action":"completed","repository":{"full_name":"o/r"},
        "workflow_run":{"name":"CI","conclusion":"failure","head_branch":"main","html_url":"https://x/1"}});
    assert_eq!(github_message("workflow_run", &run).unwrap(), "Workflow CI failed on main in o/r\nhttps://x/1");
    assert!(github_message("pull_request", &json!({"action":"labeled"})).is_none());
    assert!(github_message("push", &json!({"commits":[]})).is_none());
    assert!(github_message("unknown", &json!({})).is_none());
    let issue = json!({"action":"opened","sender":{"login":"a"},"repository":{"full_name":"o/r"},
        "issue":{"number":3,"title":"Crash","html_url":"u"}});
    assert_eq!(github_message("issues", &issue).unwrap(), "a opened issue #3 in o/r: Crash\nu");
}

#[test]
fn plain_bodies_accept_relay_slack_and_discord_shapes() {
    assert_eq!(plain_message(&json!({"content":"hi"})).unwrap(), "hi");
    assert_eq!(plain_message(&json!({"text":"hi"})).unwrap(), "hi");
    assert_eq!(
        plain_message(&json!({"embeds":[{"title":"T","description":"D","url":"https://e"}]})).unwrap(),
        "T\nD\nhttps://e"
    );
    assert!(plain_message(&json!({})).is_none());
    assert!(plain_message(&json!({"content":5})).is_some());
}
