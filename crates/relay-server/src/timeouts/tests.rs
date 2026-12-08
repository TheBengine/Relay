use super::*;
use crate::tests::{create_test_channel, new_invite, request, signup};
use serde_json::json;

#[tokio::test]
async fn timeout_blocks_posting_and_voice_until_lifted_but_not_reading_or_dms() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "timeouts", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let other = signup(&app, "Other", &new_invite(&app, &admin).await).await;
    let text = create_test_channel(&app, &admin, "text", false).await;
    let voice = create_test_channel(&app, &admin, "voice", false).await;
    let path = format!("/api/members/{}/timeout", member.user.id);

    // Ordinary members can't time anyone out, and nobody can time out themself or an admin.
    assert_eq!(
        request(
            &app,
            "PUT",
            &path,
            Some(&other.token),
            json!({"minutes":10})
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let admin_path = format!("/api/members/{}/timeout", admin.user.id);
    assert_eq!(
        request(
            &app,
            "PUT",
            &admin_path,
            Some(&admin.token),
            json!({"minutes":10})
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    for minutes in [0, MAX_MINUTES + 1] {
        assert_eq!(
            request(
                &app,
                "PUT",
                &path,
                Some(&admin.token),
                json!({"minutes":minutes})
            )
            .await
            .0,
            StatusCode::BAD_REQUEST
        );
    }

    let (status, set) = request(
        &app,
        "PUT",
        &path,
        Some(&admin.token),
        json!({"minutes":10,"reason":"Cool off"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{set}");
    assert_eq!(set["timeout"]["reason"], "Cool off");
    assert!(set["timeout"]["until_ms"].as_u64().unwrap() > now_ms());

    let (status, failure) = request(
        &app,
        "POST",
        "/api/messages",
        Some(&member.token),
        json!({"channel_id":text,"content":"hello"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(failure["code"], "timed_out");
    assert!(failure["retry_after_ms"].as_u64().unwrap() > 9 * 60_000);
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/voice/join",
            Some(&member.token),
            json!({"channel_id":voice})
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    // Reading and private messages still work.
    assert_eq!(
        request(
            &app,
            "GET",
            &format!("/api/history?channel_id={text}"),
            Some(&member.token),
            Value::Null
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/messages",
            Some(&member.token),
            json!({"recipient_id":admin.user.id,"content":"sorry"})
        )
        .await
        .0,
        StatusCode::OK
    );
    // The member can see their own timeout; moderators see it in the member list.
    assert_eq!(
        request(&app, "GET", &path, Some(&member.token), Value::Null)
            .await
            .1["timeout"]["reason"],
        "Cool off"
    );
    assert_eq!(
        request(&app, "GET", &path, Some(&other.token), Value::Null)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let members = request(&app, "GET", "/api/members", Some(&admin.token), Value::Null)
        .await
        .1;
    let listed = members
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == member.user.id.as_str())
        .unwrap();
    assert!(listed["timeout_until_ms"].as_u64().is_some());

    // Lifting it restores posting, and both actions are in the audit log.
    assert_eq!(
        request(&app, "DELETE", &path, Some(&admin.token), Value::Null)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/messages",
            Some(&member.token),
            json!({"channel_id":text,"content":"back"})
        )
        .await
        .0,
        StatusCode::OK
    );
    let actions: Vec<String> = lock(&state.0.db)
        .prepare("SELECT action FROM audit_log WHERE target_id=?1 ORDER BY sequence")
        .unwrap()
        .query_map([&member.user.id], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(actions.ends_with(&["member.timeout".into(), "member.timeout_lifted".into()]));
}

#[tokio::test]
async fn an_ended_timeout_no_longer_applies() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "timeouts-end", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let text = create_test_channel(&app, &admin, "text", false).await;
    let path = format!("/api/members/{}/timeout", member.user.id);
    assert_eq!(
        request(&app, "PUT", &path, Some(&admin.token), json!({"minutes":1}))
            .await
            .0,
        StatusCode::OK
    );
    lock(&state.0.db)
        .execute(
            "UPDATE member_timeouts SET until_ms=?2 WHERE user_id=?1",
            params![member.user.id, now_ms().saturating_sub(1)],
        )
        .unwrap();
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/messages",
            Some(&member.token),
            json!({"channel_id":text,"content":"free again"})
        )
        .await
        .0,
        StatusCode::OK
    );
    assert!(
        request(&app, "GET", &path, Some(&member.token), Value::Null)
            .await
            .1["timeout"]
            .is_null()
    );
}
