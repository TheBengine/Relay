//! Live call announcements in Discord: one message per call, carried by a
//! webhook or by the bot. Off until an administrator chooses a carrier.
use super::*;
use crate::discord_bridge::{call_count, literal, public_room};
use relay_protocol::discord_live::{
    DiscordLiveSettings, DiscordLiveView, LiveCarrier, LiveLanguage,
};

pub(crate) mod rest;
pub(crate) mod run;
pub(crate) mod secret;
#[cfg(test)]
mod tests;

const KEY: &str = "discord-live-v1";

pub(super) fn settings(db: &Connection) -> ApiResult<DiscordLiveSettings> {
    let value: Option<String> = db
        .query_row("SELECT value FROM metadata WHERE key=?1", [KEY], |r| {
            r.get(0)
        })
        .optional()?;
    match value {
        Some(v) => serde_json::from_str(&v).map_err(|_| bad("Discord live settings are damaged")),
        None => Ok(DiscordLiveSettings::default()),
    }
}

/// A carrier is chosen. The old standing status message is then switched off
/// and `/relay` answers with the live text.
pub(super) fn active(db: &Connection) -> bool {
    settings(db).is_ok_and(|s| s.carrier != LiveCarrier::Off && s.valid())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Payload {
    pub text: String,
    /// Label and address of a link button, for a carrier that can send one.
    pub button: Option<(String, String)>,
}

struct Words {
    live: &'static str,
    idle: &'static str,
    one: &'static str,
    many: &'static str,
    join: &'static str,
}

fn words(language: LiveLanguage) -> Words {
    match language {
        LiveLanguage::En => Words {
            live: "Live now on Relay",
            idle: "No call right now on Relay",
            one: "1 person in the call",
            many: "people in the call",
            join: "Join in Relay",
        },
        LiveLanguage::Da => Words {
            live: "Live nu på Relay",
            idle: "Intet opkald lige nu på Relay",
            one: "1 person i opkaldet",
            many: "personer i opkaldet",
            join: "Deltag i Relay",
        },
    }
}

fn with_join_text(mut text: String, s: &DiscordLiveSettings) -> String {
    if !s.join_text.trim().is_empty() {
        text.push_str("\n\n");
        text.push_str(&literal(s.join_text.trim()));
    }
    text
}

/// The message for a live call. `masked` puts the link in the text, for a
/// webhook; otherwise it becomes a button, for the bot.
pub(super) fn payload(
    s: &DiscordLiveSettings,
    count: usize,
    link: Option<&str>,
    masked: bool,
) -> Payload {
    let w = words(s.language);
    let mut text = format!("🔴 **{}** · {}\n", w.live, literal(s.label.trim()));
    if count == 1 {
        text.push_str(w.one);
    } else {
        text.push_str(&format!("{count} {}", w.many));
    }
    if let (true, Some(url)) = (masked, link) {
        text.push_str(&format!("\n[{}]({url})", w.join));
    }
    Payload {
        text: with_join_text(text, s),
        button: link
            .filter(|_| !masked)
            .map(|url| (w.join.into(), url.into())),
    }
}

/// The status line under a Discord voice channel while a call is live.
pub(super) fn voice_text(s: &DiscordLiveSettings, count: usize) -> String {
    let (live, people) = match s.language {
        LiveLanguage::En => (
            "Live on Relay",
            if count == 1 { "person" } else { "people" },
        ),
        LiveLanguage::Da => (
            "Live på Relay",
            if count == 1 { "person" } else { "personer" },
        ),
    };
    format!("🔴 {live} · {count} {people}")
}

pub(super) fn idle_text(s: &DiscordLiveSettings) -> String {
    let w = words(s.language);
    with_join_text(format!("{} · {}", w.idle, literal(s.label.trim())), s)
}

/// What `/relay` and the settings preview show. Never the link: the command
/// reaches the whole Discord server, wider than the chosen channel.
pub(super) fn command_text(state: &AppState, db: &Connection) -> Option<String> {
    let s = settings(db).ok()?;
    if s.carrier == LiveCarrier::Off || !s.valid() {
        return None;
    }
    let room = s.room_id.as_deref()?;
    if !public_room(db, room).ok()? {
        return None;
    }
    Some(match call_count(state, db, room) {
        0 => idle_text(&s),
        count => payload(&s, count, None, true).text,
    })
}

fn view(state: &AppState, db: &Connection) -> ApiResult<DiscordLiveView> {
    Ok(DiscordLiveView {
        preview: command_text(state, db),
        status: (*lock(&state.0.discord_live_status)).into(),
        voice_status: (*lock(&state.0.discord_live_voice_status)).into(),
        webhook_saved: lock(&state.0.discord_live_secret).current().0.is_some(),
        bot_ready: lock(&state.0.discord_credential).current().0.is_some(),
        settings: settings(db)?,
    })
}

async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<DiscordLiveView>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    crate::discord_channel_status::authorized(&db, &auth)?;
    Ok(Json(view(&state, &db)?))
}

async fn save_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<DiscordLiveSettings>,
) -> ApiResult<Json<DiscordLiveView>> {
    let auth = state.auth(&headers)?;
    let trimmed = |v: Option<String>| v.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    input.room_id = trimmed(input.room_id);
    input.voice_status_channel_id = trimmed(input.voice_status_channel_id);
    input.label = input.label.trim().into();
    input.join_text = input.join_text.trim().into();
    input.link_server = input.link_server.trim().into();
    if !input.valid() {
        return Err(bad("Choose a room and a label (80 characters), join text of at most 700 characters, a server address reachable from the internet for the link, and a Discord voice channel ID"));
    }
    let changed;
    {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        crate::discord_channel_status::authorized(&tx, &auth)?;
        if input.carrier != LiveCarrier::Off
            && !public_room(&tx, input.room_id.as_deref().unwrap_or_default())?
        {
            return Err(bad(
                "Choose a public community voice room without channel permission overrides",
            ));
        }
        changed = settings(&tx)? != input;
        if changed {
            tx.execute("INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![KEY, serde_json::to_string(&input)?])?;
            roles::audit(&tx, &auth.user.id, "discord.live.updated", KEY)?;
        }
        tx.commit()?;
    }
    if changed {
        state
            .0
            .discord_changes
            .send_modify(|v| *v = v.wrapping_add(1));
    }
    let db = lock(&state.0.db);
    Ok(Json(view(&state, &db)?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WebhookInput {
    url: zeroize::Zeroizing<String>,
}

fn webhook_changed(state: &AppState, auth: &Auth, action: &str) -> ApiResult<()> {
    let db = lock(&state.0.db);
    roles::audit(&db, &auth.user.id, action, KEY)?;
    drop(db);
    state
        .0
        .discord_changes
        .send_modify(|v| *v = v.wrapping_add(1));
    Ok(())
}

async fn save_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<WebhookInput>,
) -> ApiResult<Json<DiscordLiveView>> {
    let auth = state.auth(&headers)?;
    crate::discord_channel_status::authorized(&lock(&state.0.db), &auth)?;
    let url = relay_protocol::discord_live::webhook_url(&input.url)
        .ok_or(bad("Paste the webhook URL copied from Discord"))?;
    lock(&state.0.discord_live_secret)
        .save(&url)
        .map_err(|_| bad("The webhook URL could not be saved on this host"))?;
    webhook_changed(&state, &auth, "discord.live.webhook.saved")?;
    let db = lock(&state.0.db);
    Ok(Json(view(&state, &db)?))
}

async fn remove_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<DiscordLiveView>> {
    let auth = state.auth(&headers)?;
    crate::discord_channel_status::authorized(&lock(&state.0.db), &auth)?;
    lock(&state.0.discord_live_secret)
        .remove()
        .map_err(|_| bad("The webhook URL could not be removed on this host"))?;
    webhook_changed(&state, &auth, "discord.live.webhook.removed")?;
    let db = lock(&state.0.db);
    Ok(Json(view(&state, &db)?))
}

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/discord/live", get(get_settings).patch(save_settings))
        .route(
            "/api/discord/live/webhook",
            axum::routing::put(save_webhook).delete(remove_webhook),
        )
        .layer(DefaultBodyLimit::max(8 * 1024))
}
