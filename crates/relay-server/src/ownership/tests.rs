use super::*;
use crate::tests::{new_invite, request, signup};
use serde_json::{json, Value};

fn open(name: &str) -> (tempfile::TempDir, AppState, Router) {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), name, 0).unwrap();
    let app = router(state.clone());
    (temp, state, app)
}

async fn owner(app: &Router, who: &Session) -> Value {
    let (status, value) = request(app, "GET", "/api/bootstrap", Some(&who.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    value["owner_id"].clone()
}

async fn give(app: &Router, from: &Session, to: &str) -> (StatusCode, Value) {
    request(app, "POST", "/api/community/owner", Some(&from.token), json!({"user_id":to})).await
}

#[tokio::test]
async fn the_owner_hands_over_and_nobody_is_signed_out() {
    let (_temp, state, app) = open("owner transfer");
    let ana = signup(&app, "Ana", "").await;
    let bo = signup(&app, "Bo", &new_invite(&app, &ana).await).await;
    assert_eq!(owner(&app, &bo).await, json!(ana.user.id));
    assert_eq!(give(&app, &bo, &bo.user.id).await.0, StatusCode::FORBIDDEN);
    assert_eq!(give(&app, &ana, "nobody").await.0, StatusCode::BAD_REQUEST);

    let (status, value) = give(&app, &ana, &bo.user.id).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    assert_eq!(value["role"], "admin");
    // Both sessions still work, and the former owner is still an administrator.
    assert_eq!(owner(&app, &ana).await, json!(bo.user.id));
    assert_eq!(owner(&app, &bo).await, json!(bo.user.id));
    assert_eq!(give(&app, &ana, &ana.user.id).await.0, StatusCode::FORBIDDEN);

    // Another administrator cannot take the owner's place away.
    let path = format!("/api/members/{}", bo.user.id);
    for change in [json!({"role":"member"}), json!({"status":"banned"}), json!({"status":"removed"})] {
        let (status, value) = request(&app, "PATCH", &path, Some(&ana.token), change).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{value}");
        assert_eq!(value["error"], OWNER_PROTECTED);
    }
    // The former owner can be demoted like any administrator.
    let path = format!("/api/members/{}", ana.user.id);
    let (status, value) = request(&app, "PATCH", &path, Some(&bo.token), json!({"role":"member"})).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    assert_eq!(current(&lock(&state.0.db)).unwrap(), Some(bo.user.id));
}

#[tokio::test]
async fn an_older_community_gets_its_first_administrator_as_owner() {
    let (_temp, state, app) = open("owner migration");
    let ana = signup(&app, "Ana", "").await;
    let mut db = lock(&state.0.db);
    db.execute_batch(
        "DELETE FROM metadata WHERE key='owner_id';
         DELETE FROM schema_migrations WHERE version>=37;PRAGMA user_version=36;",
    )
    .unwrap();
    crate::community::migrate_database(&mut db).unwrap();
    let stored: String =
        db.query_row("SELECT value FROM metadata WHERE key='owner_id'", [], |r| r.get(0)).unwrap();
    assert_eq!(stored, ana.user.id);
    assert!(crate::replica::METADATA_KEYS.contains(&KEY));
}

#[tokio::test]
async fn a_backup_from_before_the_transfer_keeps_the_new_owner() {
    let (_temp, state, app) = open("owner restore");
    let ana = signup(&app, "Ana", "").await;
    let bo = signup(&app, "Bo", &new_invite(&app, &ana).await).await;
    let db = lock(&state.0.db);
    db.execute("UPDATE users SET role='admin' WHERE id=?1", [&bo.user.id]).unwrap();
    let mut restored = Connection::open_in_memory().unwrap();
    rusqlite::backup::Backup::new(&db, &mut restored)
        .unwrap()
        .run_to_completion(128, Duration::ZERO, None)
        .unwrap();
    set(&db, &bo.user.id).unwrap();
    assert_eq!(current(&restored).unwrap(), Some(ana.user.id));
    keep(&db, &restored).unwrap();
    assert_eq!(current(&restored).unwrap(), Some(bo.user.id));
}
