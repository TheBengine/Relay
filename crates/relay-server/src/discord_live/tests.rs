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
