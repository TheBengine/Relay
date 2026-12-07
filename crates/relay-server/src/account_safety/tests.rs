use super::*;
use crate::tests::{create_test_channel, new_invite, request, signup};
use http_body_util::BodyExt;
use serde_json::json;
use std::io::Read;
use tower::ServiceExt;

const PASSWORD: &str = "a-long-test-password";

async fn download(app: &Router, token: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .uri("/api/account/export")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, bytes.to_vec())
}

fn entry(archive: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, name: &str) -> String {
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

#[tokio::test]
async fn confirmation_is_per_session_short_lived_and_needs_the_password() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "confirm", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let (status, failure) = request(
        &app,
        "POST",
        "/api/password/recovery-code",
        Some(&admin.token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(failure["code"], "confirmation_required");

    assert_eq!(
        request(
            &app,
            "POST",
            "/api/account/confirm",
            Some(&admin.token),
            json!({"password":"wrong-password-here"})
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let (status, confirmed) = request(
        &app,
        "POST",
        "/api/account/confirm",
        Some(&admin.token),
        json!({"password":PASSWORD}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{confirmed}");
    let until = confirmed["confirmed_until"].as_u64().unwrap();
    assert!(until > now() && until <= now() + CONFIRM_SECONDS);
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/password/recovery-code",
            Some(&admin.token),
            Value::Null
        )
        .await
        .0,
        StatusCode::OK
    );

    // Another session of the same account is not confirmed by this one.
    let (_, second) = request(
        &app,
        "POST",
        "/api/login",
        None,
        json!({"username":"Admin","password":PASSWORD,"invite":""}),
    )
    .await;
    let second = second["token"].as_str().unwrap().to_owned();
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/password/recovery-code",
            Some(&second),
            Value::Null
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    // Once it runs out, the action asks again.
    lock(&state.0.db)
        .execute(
            "UPDATE sessions SET confirmed_until=?1",
            [now().saturating_sub(1)],
        )
        .unwrap();
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/password/recovery-code",
            Some(&admin.token),
            Value::Null
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn repeated_wrong_passwords_are_slowed_down() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "confirm-limit", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    for _ in 0..FAILURES_ALLOWED {
        assert_eq!(
            request(
                &app,
                "POST",
                "/api/account/confirm",
                Some(&admin.token),
                json!({"password":"wrong-password-here"})
            )
            .await
            .0,
            StatusCode::UNAUTHORIZED
        );
    }
    let (status, failure) = request(
        &app,
        "POST",
        "/api/account/confirm",
        Some(&admin.token),
        json!({"password":PASSWORD}),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(failure["code"], "confirm_attempts");
    clear_failures(&admin.user.id);
}

#[tokio::test]
async fn data_export_holds_own_data_only_and_never_secrets() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "export", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let channel = create_test_channel(&app, &admin, "text", false).await;
    for (session, content) in [(&member, "mine to keep"), (&admin, "someone else's words")] {
        assert_eq!(
            request(
                &app,
                "POST",
                "/api/messages",
                Some(&session.token),
                json!({"channel_id":channel,"content":content})
            )
            .await
            .0,
            StatusCode::OK
        );
    }
    lock(&state.0.db)
        .execute(
            "INSERT INTO messages(id,channel_id,author_id,content,created_at,created) VALUES('sealed',?1,?2,'relay-e2ee:v1:AAAA','2026-01-01T00:00:00Z',1)",
            params![channel, member.user.id],
        )
        .unwrap();

    assert_eq!(download(&app, &member.token).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/account/confirm",
            Some(&member.token),
            json!({"password":PASSWORD})
        )
        .await
        .0,
        StatusCode::OK
    );
    let (status, headers, bytes) = download(&app, &member.token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "application/zip");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();

    let account: Value = serde_json::from_str(&entry(&mut archive, "account.json")).unwrap();
    assert_eq!(account["account"]["username"], "Member");
    let messages: Vec<Value> = serde_json::from_str(&entry(&mut archive, "messages.json")).unwrap();
    assert_eq!(messages.len(), 2);
    assert!(messages
        .iter()
        .any(|m| m["content"] == "mine to keep" && m["encrypted"] == false));
    let sealed = messages.iter().find(|m| m["id"] == "sealed").unwrap();
    assert_eq!(sealed["encrypted"], true);
    assert!(sealed.get("content").is_none());
    let sessions = entry(&mut archive, "sessions.json");
    assert!(sessions.contains("\"this_session\": true"));

    // Nothing from other members, and no tokens, hashes or ciphertext anywhere.
    let password_hash: String = lock(&state.0.db)
        .query_row(
            "SELECT password_hash FROM users WHERE id=?1",
            [&member.user.id],
            |r| r.get(0),
        )
        .unwrap();
    for index in 0..archive.len() {
        let mut text = String::new();
        let _ = archive.by_index(index).unwrap().read_to_string(&mut text);
        assert!(!text.contains("someone else's words"));
        assert!(!text.contains(&member.token));
        assert!(!text.contains(&password_hash));
        assert!(!text.contains("token_hash"));
        assert!(!text.contains("relay-e2ee:v1:"));
    }
}

#[tokio::test]
async fn message_report_keeps_a_server_copy_after_the_message_is_deleted() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "reports", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let reporter = signup(&app, "Reporter", &new_invite(&app, &admin).await).await;
    let channel = create_test_channel(&app, &admin, "text", false).await;
    let (_, message) = request(
        &app,
        "POST",
        "/api/messages",
        Some(&member.token),
        json!({"channel_id":channel,"content":"a rude remark"}),
    )
    .await;
    let message_id = message["id"].as_str().unwrap().to_owned();

    // The reported member is taken from the message; naming someone else is refused.
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/reports",
            Some(&reporter.token),
            json!({"reported_id":admin.user.id,"reason":"Rude","share_evidence":false,"message_id":message_id})
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let (status, report) = request(
        &app,
        "POST",
        "/api/reports",
        Some(&reporter.token),
        json!({"reason":"Rude","share_evidence":false,"message_id":message_id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    // Reporting the same message again keeps the first report.
    let (_, again) = request(
        &app,
        "POST",
        "/api/reports",
        Some(&reporter.token),
        json!({"reason":"Still rude","share_evidence":false,"message_id":message_id}),
    )
    .await;
    assert_eq!(again["id"], report["id"]);

    assert_eq!(
        request(
            &app,
            "DELETE",
            &format!("/api/messages/{message_id}"),
            Some(&member.token),
            Value::Null
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    let reports: Vec<UserReport> = serde_json::from_value(
        request(&app, "GET", "/api/reports", Some(&admin.token), Value::Null)
            .await
            .1,
    )
    .unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].reported_id, member.user.id);
    assert_eq!(reports[0].message_id.as_deref(), Some(message_id.as_str()));
    assert_eq!(reports[0].channel_id.as_deref(), Some(channel.as_str()));
    assert_eq!(reports[0].message_copy, "a rude remark");

    // A message the reporter can't see can't be reported.
    let hidden = create_test_channel(&app, &admin, "text", true).await;
    let (_, secret) = request(
        &app,
        "POST",
        "/api/messages",
        Some(&admin.token),
        json!({"channel_id":hidden,"content":"staff only"}),
    )
    .await;
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/reports",
            Some(&reporter.token),
            json!({"reason":"?","share_evidence":false,"message_id":secret["id"]})
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn relay_account_only_members_confirm_with_a_fresh_sign_in() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "account-only", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    lock(&state.0.db)
        .execute(
            "UPDATE users SET password_hash=?2 WHERE id=?1",
            params![member.user.id, account_identity::login::ACCOUNT_ONLY],
        )
        .unwrap();
    // A fresh session counts as confirmation.
    assert_eq!(download(&app, &member.token).await.0, StatusCode::OK);
    // An older one has to sign in again; there is no password to ask for.
    lock(&state.0.db)
        .execute(
            "UPDATE sessions SET created_at=?2 WHERE user_id=?1",
            params![member.user.id, now() - FRESH_SIGN_IN_SECONDS - 1],
        )
        .unwrap();
    let (status, _, body) = download(&app, &member.token).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let failure: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(failure["code"], "sign_in_again");
    assert_eq!(failure["error"], SIGN_IN_AGAIN_REQUIRED);
}
