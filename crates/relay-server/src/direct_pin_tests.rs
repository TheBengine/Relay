use super::*;
use crate::tests::{new_invite, request, send_test_message, signup};

#[tokio::test]
async fn shared_dm_pins_are_pair_scoped_idempotent_and_cascading() {
    let data = tempfile::tempdir().unwrap();
    let state = AppState::open(data.path(), "DM", 0).unwrap();
    let app = router(state.clone());
    let owner = signup(&app, "Owner", "").await;
    let a = signup(&app, "Alice", &new_invite(&app, &owner).await).await;
    let b = signup(&app, "Bob", &new_invite(&app, &owner).await).await;
    let message = send_test_message(
        &app,
        &a,
        serde_json::json!({"recipient_id":b.user.id,"content":"pair only"}),
    )
    .await;
    let reply = send_test_message(&app,&b,serde_json::json!({"recipient_id":a.user.id,"reply_to_id":message.id,"content":"in thread"})).await;
    let unrelated = send_test_message(
        &app,
        &b,
        serde_json::json!({"recipient_id":a.user.id,"content":"not in thread"}),
    )
    .await;
    let thread = format!("/api/direct/{}/threads/{}", b.user.id, message.id);
    let null = serde_json::Value::Null;
    let (status, page) = request(&app, "GET", &thread, Some(&a.token), null.clone()).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["messages"].as_array().unwrap().len(), 2);
    assert_eq!(page["messages"][1]["id"], reply.id);
    assert_eq!(
        request(&app, "GET", &thread, Some(&owner.token), null.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let before = format!("{thread}?before={}", reply.id);
    assert_eq!(
        request(&app, "GET", &before, Some(&a.token), null.clone())
            .await
            .1["messages"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let invalid = format!("{thread}?before={}", unrelated.id);
    assert_ne!(
        request(&app, "GET", &invalid, Some(&a.token), null.clone())
            .await
            .0,
        StatusCode::OK
    );
    let list = |peer: &Session| format!("/api/direct/{}/pins", peer.user.id);
    let pin = |peer: &Session| format!("{}/{}", list(peer), message.id);
    for _ in 0..2 {
        assert_eq!(
            request(&app, "PUT", &pin(&a), Some(&b.token), null.clone())
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    let (status, pins) = request(&app, "GET", &list(&b), Some(&a.token), null.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pins.as_array().unwrap().len(), 1);
    assert_eq!(pins[0]["message"]["id"], message.id);
    assert_eq!(pins[0]["pinned_by"]["id"], b.user.id);
    for method in ["PUT", "DELETE"] {
        assert_eq!(
            request(&app, method, &pin(&a), Some(&owner.token), null.clone())
                .await
                .0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            request(&app, method, &pin(&owner), Some(&a.token), null.clone())
                .await
                .0,
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        request(&app, "GET", &list(&a), Some(&owner.token), null.clone())
            .await
            .1,
        serde_json::json!([])
    );
    assert_eq!(
        request(&app, "DELETE", &pin(&b), Some(&a.token), null.clone())
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        request(&app, "GET", &list(&a), Some(&b.token), null.clone())
            .await
            .1,
        serde_json::json!([])
    );
    assert_eq!(
        request(&app, "PUT", &pin(&b), Some(&a.token), null.clone())
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    lock(&state.0.db)
        .execute("DELETE FROM messages WHERE id=?1", [message.id])
        .unwrap();
    assert_eq!(
        request(&app, "GET", &list(&b), Some(&a.token), null)
            .await
            .1,
        serde_json::json!([])
    );
}
