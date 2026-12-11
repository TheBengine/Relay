use super::*;
use crate::discord_bridge::tests::ticket;
use crate::tests::{new_invite, request, signup};
use relay_protocol::discord::DiscordBridgeSettings;
use serde_json::{json, Value};

pub(super) struct World {
    pub _temp: tempfile::TempDir,
    pub state: AppState,
    pub app: Router,
    pub admin: Session,
    pub room: String,
}

pub(super) async fn world() -> World {
    let temp = tempfile::tempdir().unwrap();
    let state = AppState::open(temp.path(), "test", 0).unwrap();
    let app = router(state.clone());
    let admin = signup(&app, "PrivateAdminName", "").await;
    let room: String = lock(&state.0.db)
        .query_row(
            "SELECT id FROM channels WHERE kind='voice' AND visibility='public' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    World { _temp: temp, state, app, admin, room }
}

pub(super) fn live(room: &str) -> DiscordLiveSettings {
    DiscordLiveSettings {
        carrier: LiveCarrier::Webhook,
        room_id: Some(room.into()),
        label: "Friday games".into(),
        join_text: "Ask Ben for help.".into(),
        ..Default::default()
    }
}

pub(super) async fn save(w: &World, token: &str, s: &DiscordLiveSettings) -> (StatusCode, Value) {
    request(&w.app, "PATCH", "/api/discord/live", Some(token), serde_json::to_value(s).unwrap()).await
}

fn join(w: &World, key: u64, who: &Session) {
    lock(&w.state.0.voice).insert(key, ticket(who, &w.room));
}

#[test]
fn the_live_text_says_live_and_counts_people_in_english() {
    let s = live("r");
    assert_eq!(
        payload(&s, 1, None, true).text,
        "🔴 **Live now on Relay** · Friday games\n1 person in the call\n\nAsk Ben for help."
    );
    assert_eq!(
        payload(&DiscordLiveSettings { join_text: " ".into(), ..s }, 3, None, true).text,
        "🔴 **Live now on Relay** · Friday games\n3 people in the call"
    );
}

#[test]
fn the_live_text_follows_the_chosen_language() {
    let s = DiscordLiveSettings { language: LiveLanguage::Da, join_text: String::new(), ..live("r") };
    assert_eq!(payload(&s, 1, None, true).text, "🔴 **Live nu på Relay** · Friday games\n1 person i opkaldet");
    assert_eq!(payload(&s, 3, None, true).text, "🔴 **Live nu på Relay** · Friday games\n3 personer i opkaldet");
    assert_eq!(idle_text(&s), "Intet opkald lige nu på Relay · Friday games");
    assert_eq!(
        idle_text(&live("r")),
        "No call right now on Relay · Friday games\n\nAsk Ben for help."
    );
}

#[test]
fn a_webhook_gets_a_masked_link_and_a_bot_gets_a_button() {
    let s = DiscordLiveSettings { join_text: String::new(), ..live("r") };
    let url = "https://thebengine.github.io/Relay/#v=1&invite=c";
    let masked = payload(&s, 2, Some(url), true);
    assert_eq!(
        masked.text,
        format!("🔴 **Live now on Relay** · Friday games\n2 people in the call\n[Join in Relay]({url})")
    );
    assert_eq!(masked.button, None);
    let button = payload(&s, 2, Some(url), false);
    assert!(!button.text.contains("http"));
    assert_eq!(button.button, Some(("Join in Relay".into(), url.into())));
    let danish = payload(&DiscordLiveSettings { language: LiveLanguage::Da, ..s }, 2, Some(url), false);
    assert_eq!(danish.button.unwrap().0, "Deltag i Relay");
}

#[test]
fn markdown_links_and_mentions_typed_by_the_admin_are_escaped() {
    let s = DiscordLiveSettings {
        label: "[x](http://evil) *b*".into(),
        join_text: "@everyone [y](http://evil) `c`".into(),
        ..live("r")
    };
    let text = payload(&s, 1, None, true).text;
    assert!(text.contains(r"\[x\]\(http://evil\) \*b\*"), "{text}");
    assert!(text.contains(r"@everyone \[y\]\(http://evil\) \`c\`"), "{text}");
    assert!(!text.contains("](http"), "{text}");
    assert!(idle_text(&s).contains(r"\[x\]\(http://evil\)"));
}

#[tokio::test]
async fn only_an_admin_reads_and_saves_live_settings() {
    let w = world().await;
    let member = signup(&w.app, "PrivateMemberName", &new_invite(&w.app, &w.admin).await).await;
    let s = live(&w.room);
    assert_eq!(save(&w, &member.token, &s).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        request(&w.app, "GET", "/api/discord/live", Some(&member.token), Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, view) = save(&w, &w.admin.token, &s).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["settings"]["carrier"], "webhook");
    assert_eq!(view["settings"]["label"], "Friday games");
    let (status, view) = request(&w.app, "GET", "/api/discord/live", Some(&w.admin.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["settings"]["room_id"], json!(w.room));
    assert_eq!(view["preview"], "No call right now on Relay · Friday games\n\nAsk Ben for help.");
    let audited: i64 = lock(&w.state.0.db)
        .query_row("SELECT COUNT(*) FROM audit_log WHERE action='discord.live.updated'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(audited, 1);
}

#[tokio::test]
async fn saving_trims_text_and_refuses_bad_values() {
    let w = world().await;
    let mut s = live(&w.room);
    s.label = "  Friday games  ".into();
    s.link_server = " https://relay.example.org ".into();
    s.link_enabled = true;
    let (status, view) = save(&w, &w.admin.token, &s).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["settings"]["label"], "Friday games");
    assert_eq!(view["settings"]["link_server"], "https://relay.example.org");
    s.link_server = "http://192.168.1.5:4580".into();
    assert_eq!(save(&w, &w.admin.token, &s).await.0, StatusCode::BAD_REQUEST);
    s = live(&w.room);
    s.label = String::new();
    assert_eq!(save(&w, &w.admin.token, &s).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_room_with_channel_rules_cannot_be_shared() {
    let w = world().await;
    lock(&w.state.0.db)
        .execute("INSERT INTO channel_permissions VALUES(?1,'role','member',15)", [&w.room])
        .unwrap();
    assert_eq!(save(&w, &w.admin.token, &live(&w.room)).await.0, StatusCode::BAD_REQUEST);
    // Turning it off never needs a valid room.
    let off = DiscordLiveSettings { carrier: LiveCarrier::Off, ..live(&w.room) };
    assert_eq!(save(&w, &w.admin.token, &off).await.0, StatusCode::OK);
}

#[tokio::test]
async fn the_preview_shows_the_live_text_while_someone_is_in_the_room() {
    let w = world().await;
    assert_eq!(save(&w, &w.admin.token, &live(&w.room)).await.0, StatusCode::OK);
    join(&w, 1, &w.admin);
    let (_, view) = request(&w.app, "GET", "/api/discord/live", Some(&w.admin.token), Value::Null).await;
    assert_eq!(
        view["preview"],
        "🔴 **Live now on Relay** · Friday games\n1 person in the call\n\nAsk Ben for help."
    );
}

fn bridge(room: &str) -> DiscordBridgeSettings {
    DiscordBridgeSettings {
        enabled: true,
        status_enabled: true,
        status_channel_id: Some("33333".into()),
        application_id: "12345".into(),
        guild_id: "67890".into(),
        channel_id: Some(room.into()),
        public_label: "Old label".into(),
        join_instructions: "Old instructions".into(),
    }
}

#[tokio::test]
async fn a_chosen_carrier_switches_the_old_standing_message_off() {
    let w = world().await;
    let old = bridge(&w.room);
    assert_eq!(
        request(&w.app, "PATCH", "/api/discord", Some(&w.admin.token), serde_json::to_value(&old).unwrap()).await.0,
        StatusCode::OK
    );
    assert!(crate::discord_channel_status::standing_message_wanted(&w.state, &old));
    assert_eq!(save(&w, &w.admin.token, &live(&w.room)).await.0, StatusCode::OK);
    assert!(!crate::discord_channel_status::standing_message_wanted(&w.state, &old));
    let off = DiscordLiveSettings { carrier: LiveCarrier::Off, ..live(&w.room) };
    assert_eq!(save(&w, &w.admin.token, &off).await.0, StatusCode::OK);
    assert!(crate::discord_channel_status::standing_message_wanted(&w.state, &old));
}

#[tokio::test]
async fn the_relay_command_uses_the_live_text_and_never_a_link() {
    let w = world().await;
    let old = bridge(&w.room);
    request(&w.app, "PATCH", "/api/discord", Some(&w.admin.token), serde_json::to_value(&old).unwrap()).await;
    let mut s = live(&w.room);
    s.link_enabled = true;
    s.link_server = "https://relay.example.org".into();
    assert_eq!(save(&w, &w.admin.token, &s).await.0, StatusCode::OK);
    let quiet = crate::discord_bridge::command_content(&w.state, &old, 12345, Some(67890));
    assert_eq!(quiet, "No call right now on Relay · Friday games\n\nAsk Ben for help.");
    join(&w, 1, &w.admin);
    let busy = crate::discord_bridge::command_content(&w.state, &old, 12345, Some(67890));
    assert_eq!(busy, "🔴 **Live now on Relay** · Friday games\n1 person in the call\n\nAsk Ben for help.");
    assert!(!busy.contains("http") && !busy.contains("relay.example.org"));
}

#[tokio::test]
async fn the_server_announces_the_capability_to_admins() {
    let w = world().await;
    let (status, boot) = request(&w.app, "GET", "/api/bootstrap", Some(&w.admin.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert!(boot["capabilities"].as_array().unwrap().contains(&json!("discord-live-v1")));
}

const HOOK: &str = "https://discord.com/api/webhooks/123456789012345678/SecretHookToken_-42";

fn hook() -> relay_protocol::discord_live::WebhookUrl {
    relay_protocol::discord_live::webhook_url(HOOK).unwrap()
}

#[test]
fn a_saved_webhook_survives_a_restart_and_can_be_removed() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = secret::Store::open(temp.path());
    assert_eq!(store.current().0, None);
    let before = store.current().1;
    store.save(&hook()).unwrap();
    assert_eq!(store.current().0, Some(hook()));
    assert_ne!(store.current().1, before, "a change must restart the carrier");
    assert_eq!(secret::Store::open(temp.path()).current().0, Some(hook()));
    store.remove().unwrap();
    assert_eq!(store.current().0, None);
    assert_eq!(secret::Store::open(temp.path()).current().0, None);
}

#[cfg(unix)]
#[test]
fn the_webhook_file_is_readable_only_by_the_server() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    secret::Store::open(temp.path()).save(&hook()).unwrap();
    let folder = temp.path().join("discord-live");
    assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
    let file = std::fs::metadata(folder.join("webhook.url")).unwrap();
    assert_eq!(file.permissions().mode() & 0o777, 0o600);
}

#[test]
fn the_environment_is_used_only_while_nothing_is_saved() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = secret::Store::open(temp.path());
    let other = "https://discord.com/api/webhooks/5/FromEnvironment";
    store.environment(Some(format!(" {other} ")));
    assert_eq!(store.current().0.map(|u| u.id), Some(5));
    store.save(&hook()).unwrap();
    assert_eq!(store.current().0, Some(hook()));
    store.remove().unwrap();
    assert_eq!(store.current().0, None, "removing is an explicit choice that retires the environment value");
    let mut fresh = secret::Store::open(tempfile::tempdir().unwrap().path());
    fresh.environment(Some("not a webhook".into()));
    assert_eq!(fresh.current().0, None);
}

fn files_containing(root: &std::path::Path, needle: &[u8], skip: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if path.starts_with(skip) {
            continue;
        }
        if path.is_dir() {
            found.extend(files_containing(&path, needle, skip));
        } else if std::fs::read(&path).is_ok_and(|b| b.windows(needle.len()).any(|w| w == needle)) {
            found.push(path);
        }
    }
    found
}

#[tokio::test]
async fn an_admin_sets_the_webhook_but_nobody_can_read_it_back() {
    let w = world().await;
    let member = signup(&w.app, "PrivateMemberName", &new_invite(&w.app, &w.admin).await).await;
    let body = json!({ "url": HOOK });
    assert_eq!(
        request(&w.app, "PUT", "/api/discord/live/webhook", Some(&member.token), body.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, view) = request(&w.app, "PUT", "/api/discord/live/webhook", Some(&w.admin.token), body).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["webhook_saved"], true);
    let (_, read) = request(&w.app, "GET", "/api/discord/live", Some(&w.admin.token), Value::Null).await;
    for text in [view.to_string(), read.to_string()] {
        assert!(!text.contains("SecretHookToken"), "{text}");
        assert!(!text.contains("123456789012345678"), "{text}");
    }
    let skip = w._temp.path().join("discord-live");
    assert!(files_containing(w._temp.path(), b"SecretHookToken", &skip).is_empty());
    let audited: Vec<String> = lock(&w.state.0.db)
        .prepare("SELECT action FROM audit_log WHERE action LIKE 'discord.live.webhook.%' ORDER BY rowid")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(audited, ["discord.live.webhook.saved"]);
    let (status, view) = request(&w.app, "DELETE", "/api/discord/live/webhook", Some(&w.admin.token), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["webhook_saved"], false);
}

#[tokio::test]
async fn a_pasted_url_that_is_not_a_discord_webhook_is_refused() {
    let w = world().await;
    let (status, value) = request(
        &w.app,
        "PUT",
        "/api/discord/live/webhook",
        Some(&w.admin.token),
        json!({ "url": "https://example.org/api/webhooks/1/x" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(value["error"], "Paste the webhook URL copied from Discord");
}

// ---- Local Discord: records every request and answers like Discord does ----

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Normal,
    Forbidden,
    Gone,
    Limited,
    Silent,
}

#[derive(Clone)]
pub(super) struct Discord {
    pub calls: Arc<Mutex<Vec<Value>>>,
    pub mode: Arc<Mutex<Mode>>,
    pub guild: Arc<Mutex<&'static str>>,
    pub url: String,
    server: Arc<tokio::task::JoinHandle<()>>,
}

impl Drop for Discord {
    fn drop(&mut self) {
        if Arc::strong_count(&self.server) == 1 {
            self.server.abort();
        }
    }
}

impl Discord {
    pub(super) async fn start(state: &AppState) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let calls: Arc<Mutex<Vec<Value>>> = Default::default();
        let mode = Arc::new(Mutex::new(Mode::Normal));
        let guild = Arc::new(Mutex::new("67890"));
        let shared = (calls.clone(), mode.clone(), guild.clone());
        let app = Router::new().fallback(
            move |method: axum::http::Method, uri: axum::http::Uri, headers: HeaderMap, body: axum::body::Bytes| {
                let (calls, mode, guild) = shared.clone();
                async move { discord_answer(calls, mode, guild, method, uri, headers, body).await }
            },
        );
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        *lock(&state.0.test_discord_proxy) = Some(url.clone());
        Self { calls, mode, guild, url, server: Arc::new(server) }
    }
    pub(super) fn set(&self, mode: Mode) {
        *lock(&self.mode) = mode;
    }
    pub(super) fn calls(&self, method: &str) -> Vec<Value> {
        lock(&self.calls).iter().filter(|c| c["method"] == method).cloned().collect()
    }
    pub(super) fn writes(&self) -> Vec<Value> {
        lock(&self.calls).iter().filter(|c| c["method"] != "GET").cloned().collect()
    }
}

async fn discord_answer(
    calls: Arc<Mutex<Vec<Value>>>,
    mode: Arc<Mutex<Mode>>,
    guild: Arc<Mutex<&'static str>>,
    method: axum::http::Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    lock(&calls).push(json!({
        "method": method.as_str(),
        "path": uri.path(),
        "query": uri.query().unwrap_or(""),
        "auth": headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or(""),
        "agent": headers.get("user-agent").and_then(|v| v.to_str().ok()).unwrap_or(""),
        "body": body,
    }));
    let current = *lock(&mode);
    match current {
        Mode::Silent => {
            tokio::time::sleep(Duration::from_secs(30)).await;
            return StatusCode::GATEWAY_TIMEOUT.into_response();
        }
        Mode::Forbidden => {
            return (StatusCode::FORBIDDEN, Json(json!({"code":50013,"message":"Missing Permissions"}))).into_response()
        }
        Mode::Gone => {
            return (StatusCode::NOT_FOUND, Json(json!({"code":10015,"message":"Unknown Webhook"}))).into_response()
        }
        Mode::Limited => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({"message":"You are being rate limited.","retry_after":1.5,"global":false})),
            )
                .into_response()
        }
        Mode::Normal => {}
    }
    let path = uri.path().trim_start_matches("/api/v10/");
    let parts: Vec<&str> = path.split('/').collect();
    match (method.as_str(), parts.as_slice()) {
        ("GET", ["channels", id]) => {
            let kind = if *id == "33335" { 2 } else { 0 };
            Json(json!({"id":id,"guild_id":*lock(&guild),"type":kind,"name":"fixture"})).into_response()
        }
        ("GET", ["webhooks", id, _]) => Json(json!({"id":id,"type":1,"channel_id":"33333"})).into_response(),
        ("POST", ["channels", _, "messages"]) => Json(json!({"id":"44444","nonce":body["nonce"]})).into_response(),
        ("POST", ["webhooks", _, _]) => Json(json!({"id":"55555"})).into_response(),
        ("PATCH", _) => Json(json!({"id":parts.last()})).into_response(),
        ("DELETE", _) | ("PUT", ["channels", _, "voice-status"]) => StatusCode::NO_CONTENT.into_response(),
        _ => (StatusCode::NOT_FOUND, Json(json!({"code":0,"message":"404: Not Found"}))).into_response(),
    }
}

pub(super) fn bot_target() -> rest::Target {
    rest::Target::Bot { token: "fixture-bot-token".to_owned().into(), channel: 33333, guild: 67890 }
}
pub(super) fn hook_target() -> rest::Target {
    rest::Target::Webhook { id: 123, token: "HookToken_-".to_owned().into() }
}

fn sample(button: bool) -> Payload {
    let s = DiscordLiveSettings { join_text: String::new(), ..live("r") };
    payload(&s, 2, Some("https://thebengine.github.io/Relay/#v=1"), !button)
}

#[tokio::test]
async fn the_bot_posts_a_silent_message_with_a_link_button_and_no_mentions() {
    let w = world().await;
    let d = Discord::start(&w.state).await;
    let r = rest::Rest::new(&w.state);
    assert_eq!(r.check(&bot_target()).await, Ok(()));
    assert_eq!(r.create(&bot_target(), &sample(true), "abcdef0123456789abcd").await, Ok(44444));
    let post = &d.calls("POST")[0];
    assert_eq!(post["path"], "/api/v10/channels/33333/messages");
    assert_eq!(post["auth"], "Bot fixture-bot-token");
    assert!(post["agent"].as_str().unwrap().starts_with("DiscordBot (https://github.com/TheBengine/Relay, "));
    let body = &post["body"];
    assert_eq!(body["flags"], 4 | 4096);
    assert_eq!(body["allowed_mentions"], json!({"parse": []}));
    assert_eq!(body["nonce"], "abcdef0123456789abcd");
    assert_eq!(body["enforce_nonce"], true);
    assert!(!body["content"].as_str().unwrap().contains("http"));
    assert_eq!(
        body["components"],
        json!([{"type":1,"components":[{"type":2,"style":5,"label":"Join in Relay","url":"https://thebengine.github.io/Relay/#v=1"}]}])
    );
    assert_eq!(r.edit(&bot_target(), 44444, &sample(true)).await, Ok(()));
    let patch = &d.calls("PATCH")[0];
    assert_eq!(patch["path"], "/api/v10/channels/33333/messages/44444");
    assert_eq!(patch["body"]["flags"], 4);
    assert_eq!(patch["body"]["allowed_mentions"], json!({"parse": []}));
    assert!(patch["body"]["components"].is_array());
    assert_eq!(r.delete(&bot_target(), 44444).await, Ok(()));
    assert_eq!(d.calls("DELETE")[0]["path"], "/api/v10/channels/33333/messages/44444");
}

#[tokio::test]
async fn the_webhook_posts_with_wait_and_a_masked_link_and_no_bot_token() {
    let w = world().await;
    let d = Discord::start(&w.state).await;
    let r = rest::Rest::new(&w.state);
    assert_eq!(r.check(&hook_target()).await, Ok(()));
    assert_eq!(d.calls("GET")[0]["path"], "/api/v10/webhooks/123/HookToken_-");
    assert_eq!(r.create(&hook_target(), &sample(false), "unused").await, Ok(55555));
    let post = &d.calls("POST")[0];
    assert_eq!(post["path"], "/api/v10/webhooks/123/HookToken_-");
    assert_eq!(post["query"], "wait=true");
    assert_eq!(post["auth"], "");
    let body = &post["body"];
    assert_eq!(body["flags"], 4 | 4096);
    assert_eq!(body["allowed_mentions"], json!({"parse": []}));
    assert!(body["content"].as_str().unwrap().contains("[Join in Relay](https://thebengine.github.io/Relay/#v=1)"));
    assert!(body.get("components").is_none() && body.get("nonce").is_none());
    r.edit(&hook_target(), 55555, &sample(false)).await.unwrap();
    let patch = &d.calls("PATCH")[0];
    assert_eq!(patch["path"], "/api/v10/webhooks/123/HookToken_-/messages/55555");
    assert_eq!(patch["body"]["flags"], 4);
    r.delete(&hook_target(), 55555).await.unwrap();
    assert_eq!(d.calls("DELETE")[0]["path"], "/api/v10/webhooks/123/HookToken_-/messages/55555");
}

#[tokio::test]
async fn discord_answers_are_mapped_to_what_the_admin_can_fix() {
    let w = world().await;
    let d = Discord::start(&w.state).await;
    let r = rest::Rest::new(&w.state);
    d.set(Mode::Gone);
    assert_eq!(r.create(&hook_target(), &sample(false), "n").await, Err(rest::Failure::Gone));
    assert_eq!(r.delete(&hook_target(), 1).await, Ok(()), "an already removed message is fine");
    d.set(Mode::Forbidden);
    assert_eq!(r.create(&bot_target(), &sample(true), "n").await, Err(rest::Failure::Denied));
    d.set(Mode::Limited);
    assert_eq!(
        r.edit(&bot_target(), 1, &sample(true)).await,
        Err(rest::Failure::Limited(Duration::from_millis(1500)))
    );
    d.set(Mode::Normal);
    *lock(&d.guild) = "99999";
    assert_eq!(r.check(&bot_target()).await, Err(rest::Failure::WrongChannel));
    *lock(&d.guild) = "67890";
    let voice = rest::Target::Bot { token: "t".to_owned().into(), channel: 33335, guild: 67890 };
    assert_eq!(r.check(&voice).await, Err(rest::Failure::WrongChannel));
}

#[tokio::test]
async fn the_voice_channel_status_is_set_and_cleared_with_null() {
    let w = world().await;
    let d = Discord::start(&w.state).await;
    let r = rest::Rest::new(&w.state);
    r.voice_status("fixture-bot-token", 77777, Some("🔴 Live on Relay · 2 people")).await.unwrap();
    r.voice_status("fixture-bot-token", 77777, None).await.unwrap();
    let puts = d.calls("PUT");
    assert_eq!(puts[0]["path"], "/api/v10/channels/77777/voice-status");
    assert_eq!(puts[0]["auth"], "Bot fixture-bot-token");
    assert_eq!(puts[0]["body"], json!({"status": "🔴 Live on Relay · 2 people"}));
    assert_eq!(puts[1]["body"], json!({"status": null}));
}

#[tokio::test]
async fn a_silent_discord_gives_up_without_hanging_the_host() {
    let w = world().await;
    let d = Discord::start(&w.state).await;
    d.set(Mode::Silent);
    let r = rest::Rest::new(&w.state);
    let started = std::time::Instant::now();
    assert_eq!(r.create(&hook_target(), &sample(false), "n").await, Err(rest::Failure::Unknown));
    assert!(started.elapsed() < Duration::from_secs(12));
}
