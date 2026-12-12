use super::*;
use crate::tests::{new_invite, request, signup};
use serde_json::Value;
fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        400,
        200,
        image::Rgba([200, 40, 70, 255]),
    ))
    .write_to(&mut out, image::ImageFormat::Png)
    .unwrap();
    out.into_inner()
}
#[tokio::test]
async fn bounded_presentation_assets_authorization_crop_quota_and_restart() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "assets", 0).unwrap();
    let app = router(state.clone());
    let a = signup(&app, "Admin", "").await;
    let b = signup(&app, "Bob", &new_invite(&app, &a).await).await;
    let body = json!({"image_base64":STANDARD.encode(png()),"crop":{"x":0.25,"y":0.0,"width":0.5,"height":1.0}});
    assert_eq!(
        request(
            &app,
            "PUT",
            "/api/assets/server_icon/community",
            Some(&b.token),
            body.clone()
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let (status, icon) = request(
        &app,
        "PUT",
        "/api/assets/server_icon/community",
        Some(&a.token),
        body.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{icon}");
    let (status, banner) = request(
        &app,
        "PUT",
        &format!("/api/assets/profile_banner/{}", b.user.id),
        Some(&b.token),
        body.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{banner}");
    assert_eq!(
        request(
            &app,
            "PUT",
            &format!("/api/assets/profile_banner/{}", a.user.id),
            Some(&b.token),
            body.clone()
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(
            &app,
            "PUT",
            "/api/assets/emoji/hello_world",
            Some(&a.token),
            body.clone()
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            "PUT",
            "/api/assets/sticker/hello",
            Some(&a.token),
            body.clone()
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(list(&lock(&state.0.db)).unwrap().len(), 4);
    let bytes: Vec<u8> = lock(&state.0.db)
        .query_row(
            "SELECT data FROM presentation_assets WHERE kind='server_icon'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let image = image::load_from_memory(&bytes).unwrap();
    assert_eq!((image.width(), image.height()), (200, 200));
    assert_eq!(
        request(
            &app,
            "PUT",
            "/api/assets/emoji/invalid-name",
            Some(&a.token),
            body.clone()
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(request(&app,"PUT","/api/assets/server_banner/community",Some(&a.token),json!({"image_base64":STANDARD.encode(png()),"crop":{"x":0.8,"y":0.0,"width":0.8,"height":1.0}})).await.0,StatusCode::BAD_REQUEST);
    assert_eq!(
        request(
            &app,
            "PUT",
            "/api/assets/server_banner/community",
            Some(&a.token),
            json!({"image_base64":STANDARD.encode(b"damaged image")})
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let (total, owned) = profiles::storage_usage(&lock(&state.0.db), &b.user.id).unwrap();
    assert!(total > owned && owned > 0);
    // Legacy profile updates do not mutate the separate banner storage.
    request(
        &app,
        "PUT",
        "/api/profile",
        Some(&b.token),
        json!({"display_name":"Bob","bio":"Old client"}),
    )
    .await;
    assert!(list(&lock(&state.0.db))
        .unwrap()
        .iter()
        .any(|i| i.id == banner["id"]));
    drop(app);
    drop(state);
    let state = AppState::open_with_config(
        temp.path(),
        "restart",
        0,
        ServerConfig {
            storage_limit_bytes: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let app = router(state.clone());
    assert_eq!(
        request(
            &app,
            "PUT",
            "/api/assets/emoji/new_image",
            Some(&a.token),
            body
        )
        .await
        .0,
        StatusCode::INSUFFICIENT_STORAGE
    );
    assert_eq!(list(&lock(&state.0.db)).unwrap().len(), 4);
    assert_eq!(
        request(
            &app,
            "DELETE",
            "/api/assets/emoji/hello_world",
            Some(&a.token),
            Value::Null
        )
        .await
        .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn join_sounds_are_short_personal_voice_clips() {
    use relay_protocol::voice_clip::VoiceClip;
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "sounds", 0).unwrap();
    let app = router(state.clone());
    let a = signup(&app, "Admin", "").await;
    let b = signup(&app, "Member", &new_invite(&app, &a).await).await;
    let clip = |frames: usize| {
        STANDARD.encode(
            VoiceClip { waveform: vec![10, 200], packets: vec![vec![0xfc, 1, 2]; frames] }
                .encode()
                .unwrap(),
        )
    };
    let path = format!("/api/assets/join_sound/{}", b.user.id);
    let (status, saved) =
        request(&app, "PUT", &path, Some(&b.token), serde_json::json!({"audio_base64":clip(100)})).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["kind"], "join_sound");
    // Someone else's name, too long, not a clip, or an image: refused.
    assert_eq!(
        request(&app, "PUT", &path, Some(&a.token), serde_json::json!({"audio_base64":clip(10)})).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&app, "PUT", &path, Some(&b.token), serde_json::json!({"audio_base64":clip(151)})).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        request(&app, "PUT", &path, Some(&b.token), serde_json::json!({"audio_base64":STANDARD.encode(b"RIFF....WAVE")}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        request(&app, "PUT", &path, Some(&b.token), serde_json::json!({"image_base64":STANDARD.encode(png())}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let (_, listed) = request(&app, "GET", "/api/assets", Some(&a.token), Value::Null).await;
    assert!(listed.as_array().unwrap().iter().any(|asset| asset["kind"] == "join_sound"));
    let (status, headers, _) =
        crate::tests::request_with_headers(&app, "GET", &path, Some(&a.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], relay_protocol::voice_clip::MIME);
    assert_eq!(
        request(&app, "DELETE", &path, Some(&b.token), Value::Null).await.0,
        StatusCode::OK
    );
    assert_eq!(request(&app, "GET", &path, Some(&a.token), Value::Null).await.0, StatusCode::NOT_FOUND);
}
#[tokio::test]
async fn emoji_and_stickers_rename_in_place() {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "rename", 0).unwrap();
    let app = router(state.clone());
    let a = signup(&app, "Admin", "").await;
    let b = signup(&app, "Bob", &new_invite(&app, &a).await).await;
    let body = json!({"image_base64":STANDARD.encode(png())});
    for path in ["/api/assets/emoji/old_name", "/api/assets/emoji/taken"] {
        let (status, _) = request(&app, "PUT", path, Some(&a.token), body.clone()).await;
        assert_eq!(status, StatusCode::OK);
    }
    let before = list(&lock(&state.0.db)).unwrap();
    let old = before.iter().find(|i| i.name == "old_name").unwrap().clone();
    let rename = |name: &str| json!({ "name": name });
    // Members without the channel permission cannot rename.
    let (status, _) = request(&app, "PATCH", "/api/assets/emoji/old_name", Some(&b.token), rename("new_name")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Names follow the same rules as uploads, and must be free.
    let (status, _) = request(&app, "PATCH", "/api/assets/emoji/old_name", Some(&a.token), rename("bad-name")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = request(&app, "PATCH", "/api/assets/emoji/old_name", Some(&a.token), rename("taken")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = request(&app, "PATCH", "/api/assets/emoji/missing", Some(&a.token), rename("other")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = request(&app, "PATCH", "/api/assets/server_icon/community", Some(&a.token), rename("community")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // A rename keeps the id and image and moves to the next version.
    let (status, renamed) = request(&app, "PATCH", "/api/assets/emoji/old_name", Some(&a.token), rename("new_name")).await;
    assert_eq!(status, StatusCode::OK, "{renamed}");
    assert_eq!(renamed["id"], old.id);
    assert_eq!(renamed["name"], "new_name");
    assert_eq!(renamed["version"], old.version + 1);
    let after = list(&lock(&state.0.db)).unwrap();
    assert_eq!(after.len(), before.len());
    assert!(after.iter().all(|i| i.name != "old_name"));
    let (status, _) = request(&app, "GET", "/api/assets/emoji/new_name", Some(&a.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let audited: u32 = lock(&state.0.db)
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE action='asset.renamed' AND target_id=?1",
            [&old.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audited, 1);
}
