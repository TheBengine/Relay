use super::*;
use crate::tests::{new_invite, request, signup};
use serde_json::{json, Value};

fn open(name: &str) -> (tempfile::TempDir, AppState, Router) {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), name, 0).unwrap();
    let app = router(state.clone());
    (temp, state, app)
}

async fn health(app: &Router) -> Value {
    request(app, "GET", "/api/health", None, Value::Null).await.1
}

#[tokio::test]
async fn guests_are_on_until_the_owner_switches_them_off() {
    let (_temp, state, app) = open("guest switch");
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    assert_eq!(health(&app).await["guest_join"], true);
    let path = "/api/settings/guests";
    assert_eq!(
        request(&app, "GET", path, Some(&admin.token), Value::Null).await,
        (StatusCode::OK, json!({"enabled":true}))
    );
    for method in ["GET", "PUT"] {
        assert_eq!(
            request(&app, method, path, Some(&member.token), json!({"enabled":false})).await.0,
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(health(&app).await["guest_join"], true);
    assert_eq!(
        request(&app, "PUT", path, Some(&admin.token), json!({"enabled":false})).await,
        (StatusCode::OK, json!({"enabled":false}))
    );
    assert_eq!(health(&app).await["guest_join"], false);
    assert_eq!(
        request(&app, "GET", path, Some(&admin.token), Value::Null).await.1,
        json!({"enabled":false})
    );
    let logged: (String, String) = lock(&state.0.db)
        .query_row(
            "SELECT actor_id,target_id FROM audit_log WHERE action='server.guests'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(logged, (admin.user.id.clone(), "off".to_owned()));
    assert_eq!(
        request(&app, "PUT", path, Some(&admin.token), json!({"enabled":true})).await.1,
        json!({"enabled":true})
    );
    assert_eq!(health(&app).await["guest_join"], true);
}

#[tokio::test]
async fn a_server_without_an_owner_offers_no_guest_join() {
    let (_temp, _state, app) = open("no owner");
    assert_eq!(health(&app).await["guest_join"], false);
}

#[tokio::test]
async fn the_switch_is_replicated_and_survives_an_older_backup() {
    assert!(crate::replica::METADATA_KEYS.contains(&"guest_access"));
    let (_temp, state, app) = open("guest restore");
    let admin = signup(&app, "Admin", "").await;
    let (status, backup) =
        request(&app, "POST", "/api/admin/backups", Some(&admin.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{backup}");
    assert_eq!(
        request(&app, "PUT", "/api/settings/guests", Some(&admin.token), json!({"enabled":false}))
            .await
            .0,
        StatusCode::OK
    );
    crate::tests::confirm_sessions(&state);
    let (status, value) = request(
        &app,
        "POST",
        "/api/admin/restore",
        Some(&admin.token),
        json!({"backup_id":backup["id"],"confirm_server_id":state.server_id().unwrap()}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    assert!(!enabled(&lock(&state.0.db)));
    assert_eq!(health(&app).await["guest_join"], false);
}

#[tokio::test]
async fn migration_35_refreshes_metadata_triggers() {
    let (_temp, state, _app) = open("guest migration");
    let mut db = lock(&state.0.db);
    let triggers = |db: &Connection| -> Vec<String> {
        db.prepare("SELECT sql FROM sqlite_master WHERE type='trigger' AND name LIKE 'replica_metadata_%'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let names: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type='trigger' AND name LIKE 'replica_metadata_%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(!names.is_empty());
    for name in &names {
        db.execute_batch(&format!("DROP TRIGGER {name}")).unwrap();
    }
    db.execute("DELETE FROM schema_migrations WHERE version>=35", []).unwrap();
    db.pragma_update(None, "user_version", 34).unwrap();
    crate::community::migrate_database(&mut db).unwrap();
    let restored = triggers(&db);
    assert_eq!(restored.len(), names.len());
    assert!(restored.iter().all(|sql| sql.contains("'guest_access'")), "{restored:?}");
    assert_eq!(db.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0)).unwrap(), SCHEMA_VERSION);
}

async fn guest(app: &Router, name: &str, invite: &str) -> (StatusCode, Value) {
    request(app, "POST", "/api/guest", None, json!({"name":name,"invite":invite})).await
}

async fn join(app: &Router, admin: &Session, name: &str) -> Session {
    let (status, value) = guest(app, name, &new_invite(app, admin).await).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    serde_json::from_value(value).unwrap()
}

fn count(state: &AppState, sql: &str) -> i64 {
    lock(&state.0.db).query_row(sql, [], |r| r.get(0)).unwrap()
}

fn digits(text: &str) -> bool {
    text.len() == 4 && text.bytes().all(|b| b.is_ascii_digit())
}

#[tokio::test]
async fn a_guest_joins_with_a_name_and_an_invitation() {
    let (_temp, state, app) = open("guest join");
    let admin = signup(&app, "Admin", "").await;
    let invite = new_invite(&app, &admin).await;
    let (status, value) = guest(&app, "  Søren K ", &invite).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    let session: Session = serde_json::from_value(value).unwrap();
    assert_eq!(session.user.role, "guest");
    assert_eq!(session.user.profile.display_name, "Søren K");
    let suffix = session.user.username.strip_prefix("soren-k-").expect(&session.user.username);
    assert!(digits(suffix), "{}", session.user.username);
    let (status, bootstrap) =
        request(&app, "GET", "/api/bootstrap", Some(&session.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bootstrap["user"]["role"], "guest");
    assert_eq!(count(&state, "SELECT remaining_uses FROM invites"), 0);
    assert_eq!(
        lock(&state.0.db)
            .query_row(
                "SELECT invite_id FROM member_invitations WHERE user_id=?1",
                [&session.user.id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        token_hash(&invite)
    );
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM community_system_events WHERE kind='joined'"),
        2
    );
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM membership WHERE status='active'"),
        2
    );
    // No password ever opens a guest.
    for password in ["!guest-account-cannot-sign-in", "a-long-test-password"] {
        assert_eq!(
            request(
                &app,
                "POST",
                "/api/login",
                None,
                json!({"username":session.user.username,"password":password})
            )
            .await
            .0,
            StatusCode::UNAUTHORIZED
        );
    }
}

#[tokio::test]
async fn a_guest_needs_a_valid_invitation_exactly_once() {
    let (_temp, state, app) = open("guest invite");
    let admin = signup(&app, "Admin", "").await;
    for invite in ["", "not-an-invitation"] {
        assert_eq!(guest(&app, "Visitor", invite).await.0, StatusCode::FORBIDDEN);
    }
    let invite = new_invite(&app, &admin).await;
    assert_eq!(guest(&app, "Visitor", &invite).await.0, StatusCode::OK);
    assert_eq!(guest(&app, "Second", &invite).await.0, StatusCode::FORBIDDEN);
    assert_eq!(count(&state, "SELECT COUNT(*) FROM users"), 2);
}

#[tokio::test]
async fn guests_off_refuses_before_spending_the_invitation() {
    let (_temp, state, app) = open("guests off");
    let admin = signup(&app, "Admin", "").await;
    let invite = new_invite(&app, &admin).await;
    request(&app, "PUT", "/api/settings/guests", Some(&admin.token), json!({"enabled":false})).await;
    let (status, value) = guest(&app, "Visitor", &invite).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(value["code"], "guests_off", "{value}");
    assert_eq!(count(&state, "SELECT remaining_uses FROM invites"), 1);
    assert_eq!(count(&state, "SELECT COUNT(*) FROM users"), 1);
    // The same invitation still opens an ordinary account.
    signup(&app, "Member", &invite).await;
}

#[tokio::test]
async fn a_guest_cannot_be_the_first_owner_or_join_friends() {
    let (_temp, state, app) = open("guest first");
    assert_eq!(guest(&app, "Visitor", "").await.0, StatusCode::FORBIDDEN);
    assert_eq!(count(&state, "SELECT COUNT(*) FROM users"), 0);
    let temp = tempfile::tempdir().unwrap();
    let people = AppState::open_with_config(
        temp.path(),
        "friends",
        0,
        ServerConfig {
            people: true,
            account_provider: Some(
                account_identity::Provider::new(
                    "https://accounts.example.test/realms/relay-accounts",
                    "relay-desktop",
                    "https://people.example.test",
                )
                .unwrap(),
            ),
            ..Default::default()
        },
    )
    .unwrap();
    lock(&people.0.db)
        .execute_batch("INSERT INTO users VALUES('u1','someone','x','member');INSERT INTO invites(code_hash,expires,remaining_uses,label) VALUES('h',9999999999,5,'')")
        .unwrap();
    assert_eq!(guest(&router(people.clone()), "Visitor", "any").await.0, StatusCode::FORBIDDEN);
    assert_eq!(count(&people, "SELECT COUNT(*) FROM users"), 1);
}

#[tokio::test]
async fn a_guest_name_must_be_free_and_plain() {
    let (_temp, state, app) = open("guest names");
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Benjamin", &new_invite(&app, &admin).await).await;
    lock(&state.0.db)
        .execute(
            "UPDATE user_profiles SET display_name='Ben the Host' WHERE user_id=?1",
            [&member.user.id],
        )
        .unwrap();
    let invite = {
        let (_, value) = request(&app, "POST", "/api/invites", Some(&admin.token), json!({"max_uses":5})).await;
        value["code"].as_str().unwrap().to_owned()
    };
    let long = "x".repeat(33);
    for name in ["a", " b ", long.as_str(), "new\nline", "evil\u{202e}name", ""] {
        assert_eq!(guest(&app, name, &invite).await.0, StatusCode::BAD_REQUEST, "{name:?}");
    }
    for name in ["benjamin", "BENJAMIN", "ben the host", "admin"] {
        let (status, value) = guest(&app, name, &invite).await;
        assert_eq!(status, StatusCode::CONFLICT, "{name} {value}");
    }
    assert_eq!(count(&state, "SELECT MAX(remaining_uses) FROM invites"), 5);
    assert_eq!(guest(&app, "Visitor", &invite).await.0, StatusCode::OK);
    assert_eq!(guest(&app, "visitor", &invite).await.0, StatusCode::CONFLICT);
    assert_eq!(count(&state, "SELECT MAX(remaining_uses) FROM invites"), 4);
}

#[tokio::test]
async fn a_name_without_ascii_letters_still_joins() {
    let (_temp, _state, app) = open("guest emoji");
    let admin = signup(&app, "Admin", "").await;
    let session = join(&app, &admin, "🎮🎮").await;
    assert_eq!(session.user.profile.display_name, "🎮🎮");
    let suffix = session.user.username.strip_prefix("guest-").expect(&session.user.username);
    assert!(digits(suffix), "{}", session.user.username);
}

#[tokio::test]
async fn guests_stop_at_the_caps() {
    let (_temp, state, app) = open("guest caps");
    let admin = signup(&app, "Admin", "").await;
    let fill = |role: &str, from: u32, to: u32| {
        let db = lock(&state.0.db);
        for n in from..to {
            db.execute(
                "INSERT INTO users VALUES(?1,?2,'x',?3)",
                params![format!("fill-{n}"), format!("fill-{n}"), role],
            )
            .unwrap();
            db.execute("INSERT INTO membership(user_id) VALUES(?1)", [format!("fill-{n}")])
                .unwrap();
        }
    };
    fill("guest", 0, MAX_GUESTS - 1);
    join(&app, &admin, "Last guest").await;
    let (status, value) = guest(&app, "One too many", &new_invite(&app, &admin).await).await;
    assert_eq!(status, StatusCode::CONFLICT, "{value}");
    // Removed guests free their seats.
    lock(&state.0.db)
        .execute("UPDATE membership SET status='removed' WHERE user_id LIKE 'fill-%'", [])
        .unwrap();
    join(&app, &admin, "Room again").await;
    // A server at the size an encrypted conversation supports takes no more guests.
    lock(&state.0.db).execute("DELETE FROM membership WHERE user_id LIKE 'fill-%'", []).unwrap();
    lock(&state.0.db).execute("DELETE FROM users WHERE id LIKE 'fill-%'", []).unwrap();
    let active = count(&state, "SELECT COUNT(*) FROM membership WHERE status='active'") as u32;
    fill("member", 100, 100 + MAX_MEMBERS_FOR_GUESTS - active);
    let invite = new_invite(&app, &admin).await;
    assert_eq!(guest(&app, "Full house", &invite).await.0, StatusCode::CONFLICT);
    assert_eq!(count(&state, "SELECT remaining_uses FROM invites WHERE remaining_uses>0"), 1);
}

async fn general(app: &Router, session: &Session) -> String {
    let (_, bootstrap) = request(app, "GET", "/api/bootstrap", Some(&session.token), Value::Null).await;
    bootstrap["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "general")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn a_guest_has_member_rights_and_nothing_more() {
    let (_temp, state, app) = open("guest rights");
    let admin = signup(&app, "Admin", "").await;
    let visitor = join(&app, &admin, "Visitor").await;
    let channel = general(&app, &visitor).await;
    crate::tests::send_test_message(&app, &visitor, json!({"channel_id":channel,"content":"hello"})).await;
    assert_eq!(
        request(&app, "POST", "/api/invites", Some(&visitor.token), Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, role) = request(
        &app,
        "POST",
        "/api/roles",
        Some(&admin.token),
        json!({"id":"","name":"Inviters","color":0,"position":1,"permissions":PERMISSION_INVITES}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{role}");
    let role_id = role["id"].as_str().unwrap();
    let (status, _) = request(
        &app,
        "PUT",
        &format!("/api/members/{}/roles", visitor.user.id),
        Some(&admin.token),
        json!({"user_id":visitor.user.id,"role_ids":[role_id]}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    lock(&state.0.db)
        .execute("INSERT INTO member_roles VALUES(?1,?2)", params![visitor.user.id, role_id])
        .unwrap();
    assert_eq!(roles::permissions(&lock(&state.0.db), &visitor.user.id).unwrap(), 15);
    assert_eq!(
        request(&app, "POST", "/api/invites", Some(&visitor.token), Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_guest_cannot_be_promoted_but_can_be_removed() {
    let (_temp, _state, app) = open("guest promote");
    let admin = signup(&app, "Admin", "").await;
    let moderator = signup(&app, "Moderator", &new_invite(&app, &admin).await).await;
    request(
        &app,
        "PATCH",
        &format!("/api/members/{}", moderator.user.id),
        Some(&admin.token),
        json!({"role":"moderator"}),
    )
    .await;
    // A role change ends the member's sessions; sign in again as moderator.
    let (status, value) = request(
        &app,
        "POST",
        "/api/login",
        None,
        json!({"username":"Moderator","password":"a-long-test-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    let moderator: Session = serde_json::from_value(value).unwrap();
    assert_eq!(moderator.user.role, "moderator");
    let visitor = join(&app, &admin, "Visitor").await;
    let path = format!("/api/members/{}", visitor.user.id);
    for role in ["moderator", "admin", "member"] {
        let (status, value) =
            request(&app, "PATCH", &path, Some(&admin.token), json!({"role":role})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{role} {value}");
        assert!(value["error"].as_str().unwrap().contains("keep their place"), "{value}");
    }
    let (status, value) =
        request(&app, "PATCH", &path, Some(&moderator.token), json!({"status":"removed"})).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    assert_eq!(value["role"], "guest");
    assert_eq!(
        request(&app, "GET", "/api/bootstrap", Some(&visitor.token), Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn channel_rules_for_members_bind_guests() {
    let (_temp, state, app) = open("guest channel rules");
    let admin = signup(&app, "Admin", "").await;
    let visitor = join(&app, &admin, "Visitor").await;
    let channel = general(&app, &admin).await;
    lock(&state.0.db)
        .execute(
            "INSERT INTO channel_permissions VALUES(?1,'role','member',?2)",
            params![channel, PERMISSION_READ],
        )
        .unwrap();
    let (status, value) = request(
        &app,
        "POST",
        "/api/messages",
        Some(&visitor.token),
        json!({"channel_id":channel,"content":"read only"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{value}");
}

#[tokio::test]
async fn a_guest_cannot_rename_to_a_name_in_use() {
    let (_temp, _state, app) = open("guest rename");
    let admin = signup(&app, "Admin", "").await;
    let visitor = join(&app, &admin, "Visitor").await;
    let (status, value) = request(
        &app,
        "PUT",
        "/api/profile",
        Some(&visitor.token),
        json!({"display_name":"ADMIN","bio":""}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{value}");
    let (status, value) = request(
        &app,
        "PUT",
        "/api/profile",
        Some(&visitor.token),
        json!({"display_name":"Visitor Two","bio":""}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    // An empty display name falls back to the username, which is the guest's own.
    assert_eq!(
        request(&app, "PUT", "/api/profile", Some(&visitor.token), json!({"display_name":"","bio":"hi"}))
            .await
            .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_guest_gets_no_reset_or_recovery_code() {
    let (_temp, state, app) = open("guest codes");
    let admin = signup(&app, "Admin", "").await;
    let visitor = join(&app, &admin, "Visitor").await;
    crate::tests::confirm_sessions(&state);
    let (status, value) = request(
        &app,
        "POST",
        &format!("/api/members/{}/password-reset", visitor.user.id),
        Some(&admin.token),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{value}");
    let (status, value) =
        request(&app, "POST", "/api/password/recovery-code", Some(&visitor.token), Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{value}");
}

#[tokio::test]
async fn a_guest_keeps_their_place_with_a_password() {
    let (_temp, state, app) = open("guest keep");
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let visitor = join(&app, &admin, "Visitor").await;
    lock(&state.0.db)
        .execute(
            "INSERT INTO crypto_devices(user_id,device_id,identity,key_package,active) VALUES(?1,'dev-1','{}','',1)",
            [&visitor.user.id],
        )
        .unwrap();
    let keep = |token: String, body: Value| {
        let app = app.clone();
        async move { request(&app, "POST", "/api/guest/keep", Some(&token), body).await }
    };
    let good = json!({"username":"visitor","password":"a-long-test-password"});
    assert_eq!(
        keep(visitor.token.clone(), json!({"username":"visitor","password":"too-short"})).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        keep(visitor.token.clone(), json!({"username":"member","password":"a-long-test-password"})).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(keep(member.token.clone(), good.clone()).await.0, StatusCode::FORBIDDEN);
    let (status, user) = keep(visitor.token.clone(), good.clone()).await;
    assert_eq!(status, StatusCode::OK, "{user}");
    assert_eq!(user["id"], visitor.user.id.as_str());
    assert_eq!(user["role"], "member");
    assert_eq!(user["username"], "visitor");
    assert_eq!(
        request(&app, "GET", "/api/bootstrap", Some(&visitor.token), Value::Null).await.0,
        StatusCode::OK
    );
    let (status, value) = request(&app, "POST", "/api/login", None, good.clone()).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    assert_eq!(value["user"]["id"], visitor.user.id.as_str());
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM crypto_devices WHERE device_id='dev-1' AND active=1"),
        1
    );
    assert_eq!(keep(visitor.token.clone(), good).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM audit_log WHERE action='guest.kept'"),
        1
    );
}

#[tokio::test]
async fn a_guest_without_a_session_is_removed() {
    let (_temp, state, app) = open("guest expiry");
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
    let visitor = join(&app, &admin, "Visitor").await;
    lock(&state.0.db)
        .execute(
            "INSERT INTO crypto_devices(user_id,device_id,identity,key_package,active) VALUES(?1,'guest-dev','{}','',1)",
            [&visitor.user.id],
        )
        .unwrap();
    assert!(expire(&state).unwrap().is_empty());
    lock(&state.0.db)
        .execute_batch("DELETE FROM sessions")
        .unwrap();
    assert_eq!(expire(&state).unwrap(), vec![visitor.user.id.clone()]);
    let status: String = lock(&state.0.db)
        .query_row("SELECT status FROM membership WHERE user_id=?1", [&visitor.user.id], |r| r.get(0))
        .unwrap();
    assert_eq!(status, "removed");
    for user in [&admin.user.id, &member.user.id] {
        let status: String = lock(&state.0.db)
            .query_row("SELECT status FROM membership WHERE user_id=?1", [user], |r| r.get(0))
            .unwrap();
        assert_eq!(status, "active");
    }
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM community_system_events WHERE kind='left'"),
        1
    );
    let fresh = signup(&app, "Fresh", &new_invite(&app, &signup_admin_again(&app).await).await).await;
    let (_, directory) =
        request(&app, "GET", "/api/e2ee/directory", Some(&fresh.token), Value::Null).await;
    assert!(
        !directory.to_string().contains("guest-dev"),
        "{directory}"
    );
    assert!(expire(&state).unwrap().is_empty());
}

async fn signup_admin_again(app: &Router) -> Session {
    let (status, value) = request(
        app,
        "POST",
        "/api/login",
        None,
        json!({"username":"Admin","password":"a-long-test-password"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    serde_json::from_value(value).unwrap()
}

#[tokio::test]
async fn invisible_characters_never_make_a_lookalike_name() {
    let (_temp, state, app) = open("guest lookalikes");
    let admin = signup(&app, "Admin", "").await;
    let member = signup(&app, "Benjamin", &new_invite(&app, &admin).await).await;
    let _ = member;
    let invite = {
        let (_, value) = request(&app, "POST", "/api/invites", Some(&admin.token), json!({"max_uses":5})).await;
        value["code"].as_str().unwrap().to_owned()
    };
    // Joining: invisible or default-ignorable code points are refused.
    for name in ["Ben\u{2060}jamin", "Ben\u{ad}jamin", "Benj\u{34f}amin", "Ben\u{200b}jamin"] {
        assert_eq!(guest(&app, name, &invite).await.0, StatusCode::BAD_REQUEST, "{name:?}");
    }
    // Compatibility forms of a name in use count as that name.
    assert_eq!(guest(&app, "\u{ff22}enjamin", &invite).await.0, StatusCode::CONFLICT);
    // An emoji with its presentation selector is still a fine name.
    assert_eq!(guest(&app, "Heart \u{2764}\u{fe0f}", &invite).await.0, StatusCode::OK);
    let visitor = join(&app, &admin, "Visitor").await;
    // Renaming: the same rules as joining.
    for name in ["Ben\u{200b}jamin", "Ben\u{2060}jamin", "\u{ff22}enjamin"] {
        let (status, value) = request(
            &app,
            "PUT",
            "/api/profile",
            Some(&visitor.token),
            json!({"display_name":name,"bio":""}),
        )
        .await;
        assert!(status.is_client_error(), "{name:?} {value}");
    }
    let _ = state;
}

#[tokio::test]
async fn without_a_valid_invitation_the_name_check_says_nothing() {
    let (_temp, state, app) = open("guest probing");
    let admin = signup(&app, "Admin", "").await;
    signup(&app, "Benjamin", &new_invite(&app, &admin).await).await;
    for name in ["Benjamin", "Nobody Here"] {
        let (status, value) = guest(&app, name, "not-a-real-invitation").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{name} {value}");
    }
    let invite = new_invite(&app, &admin).await;
    assert_eq!(guest(&app, "Benjamin", &invite).await.0, StatusCode::CONFLICT);
    // The refusal did not spend the invitation.
    assert_eq!(guest(&app, "Somebody", &invite).await.0, StatusCode::OK);
    let _ = state;
}

#[tokio::test]
async fn a_guest_has_no_password_to_change_or_secure() {
    let (_temp, state, app) = open("guest account");
    let admin = signup(&app, "Admin", "").await;
    let visitor = join(&app, &admin, "Visitor").await;
    let calls = [
        ("PATCH", "/api/password", json!({"current_password":"","new_password":"a-long-new-passphrase-1"})),
        ("PATCH", "/api/password", json!({"current_password":NO_PASSWORD,"new_password":"a-long-new-passphrase-1"})),
        ("POST", "/api/authenticator", json!({"action":"setup","password":""})),
        ("POST", "/api/passkeys/register/options", json!({})),
        ("POST", "/api/account-link", json!({"action":"challenge","password":""})),
    ];
    for (method, path, body) in calls {
        let (status, value) = request(&app, method, path, Some(&visitor.token), body).await;
        assert!(status.is_client_error(), "{method} {path}: {status} {value}");
    }
    assert_eq!(
        count(&state, &format!("SELECT COUNT(*) FROM users WHERE role='guest' AND password_hash='{NO_PASSWORD}'")),
        1
    );
    assert_eq!(count(&state, "SELECT COUNT(*) FROM passkeys"), 0);
}

#[tokio::test]
async fn hosting_roles_are_never_offered_to_a_guest() {
    let (_temp, _state, app) = open("guest hosting");
    let admin = signup(&app, "Admin", "").await;
    let visitor = join(&app, &admin, "Visitor").await;
    let (status, value) = request(
        &app,
        "POST",
        "/api/hosting/offers",
        Some(&admin.token),
        json!({"user_id":visitor.user.id,"roles":["replica"]}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{value}");
    assert_eq!(value["error"], KEEP_PLACE_FIRST);
}

#[tokio::test]
async fn a_guest_can_download_their_own_data() {
    use tower::ServiceExt;
    let (_temp, _state, app) = open("guest export");
    let admin = signup(&app, "Admin", "").await;
    let visitor = join(&app, &admin, "Visitor").await;
    let response = app
        .clone()
        .oneshot(
            axum::http::Request::get("/api/account/export")
                .header("authorization", format!("Bearer {}", visitor.token))
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}
