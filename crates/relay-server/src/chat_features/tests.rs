use super::*;
use crate::tests::{new_invite, request, signup};
use serde_json::{json, Value};

pub(crate) struct Open {
    pub _temp: tempfile::TempDir,
    pub app: Router,
    pub admin: Session,
    pub member: Session,
    pub general: String,
}

pub(crate) async fn general(app: &Router, token: &str) -> String {
    let (_, bootstrap) = request(app, "GET", "/api/bootstrap", Some(token), Value::Null).await;
    bootstrap["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "text")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub(crate) async fn set_open(app: &Router, admin: &Session) {
    let (_, bootstrap) = request(app, "GET", "/api/bootstrap", Some(&admin.token), Value::Null).await;
    let revision = bootstrap["protection"]["revision"].as_u64().unwrap_or(0);
    let (status, body) = request(
        app,
        "PUT",
        "/api/protection",
        Some(&admin.token),
        json!({"level":"open","expected_revision":revision}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// A community with an owner and one member, still protected.
pub(crate) async fn community() -> Open {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "Features", 0).unwrap();
    let app = router(state);
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let general = general(&app, &admin.token).await;
    Open { _temp: temp, app, admin, member, general }
}

async fn post(app: &Router, token: &str, channel: &str, content: &str) -> Value {
    let (status, body) = request(
        app,
        "POST",
        "/api/messages",
        Some(token),
        json!({"channel_id":channel,"content":content}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn search(app: &Router, token: &str, query: &str) -> (StatusCode, Value) {
    request(app, "GET", &format!("/api/search?{query}"), Some(token), Value::Null).await
}

fn contents(page: &Value) -> Vec<String> {
    page["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["content"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn search_words_are_quoted_and_the_last_is_a_prefix() {
    assert_eq!(fts_query("hello wor").unwrap(), "\"hello\" \"wor\"*");
    assert_eq!(fts_query(" say \"NEAR\" OR ").unwrap(), "\"say\" \"NEAR\" \"OR\"*");
    assert!(fts_query("   ").is_none());
    assert!(fts_query("\"\"").is_none());
    assert!(fts_query("a b c d e f g h i").is_none());
    assert!(fts_query(&"x".repeat(65)).is_none());
}

#[tokio::test]
async fn switches_start_off_and_only_administrators_change_them() {
    let f = community().await;
    let (status, features) =
        request(&f.app, "GET", "/api/settings/chat-features", Some(&f.member.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(features, json!({"settings":{"link_previews":false,"community_search":false},"available":false}));
    let on = json!({"link_previews":true,"community_search":true});
    assert_eq!(
        request(&f.app, "PUT", "/api/settings/chat-features", Some(&f.member.token), on.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&f.app, "PUT", "/api/settings/chat-features", Some(&f.admin.token), json!({"link_previews":true,"other":1}))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, saved) =
        request(&f.app, "PUT", "/api/settings/chat-features", Some(&f.admin.token), on).await;
    assert_eq!(status, StatusCode::OK);
    // Kept, but not available while the community is protected.
    assert_eq!(saved["available"], false);
    let (_, bootstrap) = request(&f.app, "GET", "/api/bootstrap", Some(&f.member.token), Value::Null).await;
    assert_eq!(bootstrap["chat_features"]["settings"]["community_search"], true);
    assert_eq!(bootstrap["chat_features"]["available"], false);
    assert!(bootstrap["capabilities"].as_array().unwrap().contains(&json!("community-search-v1")));
    set_open(&f.app, &f.admin).await;
    let (_, bootstrap) = request(&f.app, "GET", "/api/bootstrap", Some(&f.member.token), Value::Null).await;
    assert_eq!(bootstrap["chat_features"]["available"], true);
}

#[tokio::test]
async fn community_search_is_opt_in_and_respects_channel_access() {
    let f = community().await;
    set_open(&f.app, &f.admin).await;
    post(&f.app, &f.member.token, &f.general, "the blue whale sings").await;
    assert_eq!(search(&f.app, &f.member.token, "q=whale").await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        request(
            &f.app,
            "PUT",
            "/api/settings/chat-features",
            Some(&f.admin.token),
            json!({"link_previews":false,"community_search":true})
        )
        .await
        .0,
        StatusCode::OK
    );
    let (status, staff) = request(
        &f.app,
        "POST",
        "/api/channels",
        Some(&f.admin.token),
        json!({"name":"staff","kind":"text","visibility":"private"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{staff}");
    let staff = staff["id"].as_str().unwrap().to_owned();
    let (status, second) = request(
        &f.app,
        "POST",
        "/api/channels",
        Some(&f.admin.token),
        json!({"name":"random","kind":"text"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{second}");
    let second = second["id"].as_str().unwrap().to_owned();
    post(&f.app, &f.admin.token, &staff, "the secret whale plan").await;
    post(&f.app, &f.admin.token, &second, "whales everywhere").await;
    post(&f.app, &f.admin.token, &second, "nothing to see").await;

    let (status, page) = search(&f.app, &f.member.token, "q=whale").await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(contents(&page), vec!["whales everywhere", "the blue whale sings"]);
    let (_, page) = search(&f.app, &f.admin.token, "q=whale").await;
    assert_eq!(contents(&page).len(), 3);
    let (_, page) = search(&f.app, &f.admin.token, "q=whale&limit=1").await;
    assert_eq!(contents(&page), vec!["whales everywhere"]);
    let before = page["next_before"].as_u64().unwrap();
    let (_, page) = search(&f.app, &f.admin.token, &format!("q=whale&limit=1&before={before}")).await;
    assert_eq!(contents(&page), vec!["the secret whale plan"]);
    let (_, page) = search(&f.app, &f.admin.token, &format!("q=whale&author_id={}", f.member.user.id)).await;
    assert_eq!(contents(&page), vec!["the blue whale sings"]);
    let (_, page) = search(&f.app, &f.admin.token, &format!("q=whale&channel_id={second}")).await;
    assert_eq!(contents(&page), vec!["whales everywhere"]);
    let (_, page) = search(&f.app, &f.admin.token, "q=whale&has_file=true").await;
    assert!(contents(&page).is_empty());
    assert_eq!(
        search(&f.app, &f.member.token, &format!("q=whale&channel_id={staff}")).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(search(&f.app, &f.member.token, "q=%20").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(search(&f.app, &f.member.token, "q=a&limit=51").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        request(&f.app, "GET", "/api/search?q=whale", None, Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
}
