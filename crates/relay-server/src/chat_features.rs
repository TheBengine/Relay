//! Owner switches for host-side chat features, and community-wide search.
//!
//! Search reuses the SQLite FTS5 table (`message_search`) that the host has
//! kept for open messages since schema 3, so turning it on starts no extra
//! process and builds no new index. Encrypted messages are never indexed.
use super::*;
use relay_protocol::chat_features::{ChatFeatureSettings, ChatFeatures, SearchPage};
use std::collections::HashMap;
use std::sync::OnceLock;

#[cfg(test)]
pub(crate) mod tests;

const KEY: &str = "chat_features.v1";
const SEARCHES_PER_MINUTE: u32 = 30;
const MAX_TERMS: usize = 8;
const MAX_TERM_BYTES: usize = 64;

pub(super) fn settings(db: &Connection) -> ApiResult<ChatFeatureSettings> {
    let value: Option<String> = db
        .query_row("SELECT value FROM metadata WHERE key=?1", [KEY], |r| r.get(0))
        .optional()?;
    match value {
        Some(value) => serde_json::from_str(&value).map_err(|_| bad("Chat feature settings are damaged")),
        None => Ok(ChatFeatureSettings::default()),
    }
}

/// Available only in open communities, and never on the Friends service.
pub(super) fn available(state: &AppState, db: &Connection) -> ApiResult<bool> {
    Ok(!state.0.config.people && protection::current(db)?.level == ProtectionLevel::Open)
}

pub(super) fn current(state: &AppState, db: &Connection) -> ApiResult<ChatFeatures> {
    Ok(ChatFeatures {
        settings: settings(db)?,
        available: available(state, db)?,
    })
}

pub(super) async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<ChatFeatures>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    active_user(&db, &auth.user.id)?;
    Ok(Json(current(&state, &db)?))
}

pub(super) async fn put_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChatFeatureSettings>,
) -> ApiResult<Json<ChatFeatures>> {
    let auth = state.auth(&headers)?;
    if state.0.config.people {
        return Err(forbidden());
    }
    let result = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        active_user(&tx, &auth.user.id)?;
        roles::require(&tx, &auth.user.id, PERMISSION_ADMIN)?;
        let previous = settings(&tx)?;
        if previous != input {
            tx.execute(
                "INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![KEY, serde_json::to_string(&input)?],
            )?;
            roles::audit(&tx, &auth.user.id, "chat_features.updated", KEY)?;
        }
        let result = current(&state, &tx)?;
        tx.commit()?;
        result
    };
    if !result.settings.link_previews {
        link_previews::forget_all();
    }
    state.notify("channels", None, None, None);
    Ok(Json(result))
}

#[derive(Deserialize)]
pub(super) struct SearchQuery {
    q: String,
    #[serde(default)]
    channel_id: Option<String>,
    #[serde(default)]
    author_id: Option<String>,
    #[serde(default)]
    has_file: Option<bool>,
    #[serde(default)]
    before: Option<u64>,
    #[serde(default)]
    limit: Option<u32>,
}

/// Every word must appear; the last one may be the start of a word.
pub(super) fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split_whitespace()
        .map(|term| term.replace('"', ""))
        .filter(|term| !term.is_empty())
        .take(MAX_TERMS + 1)
        .collect();
    if terms.is_empty() || terms.len() > MAX_TERMS || terms.iter().any(|t| t.len() > MAX_TERM_BYTES) {
        return None;
    }
    let last = terms.len() - 1;
    Some(
        terms
            .iter()
            .enumerate()
            .map(|(i, term)| if i == last { format!("\"{term}\"*") } else { format!("\"{term}\"") })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn allow_search(user_id: &str) -> bool {
    static RATES: OnceLock<Mutex<HashMap<String, (u64, u32)>>> = OnceLock::new();
    let mut rates = lock(RATES.get_or_init(Default::default));
    let timestamp = now_ms();
    rates.retain(|_, (start, _)| timestamp.saturating_sub(*start) < 60_000);
    if rates.len() >= 10_000 && !rates.contains_key(user_id) {
        return false;
    }
    let entry = rates.entry(user_id.to_owned()).or_insert((timestamp, 0));
    entry.1 += 1;
    entry.1 <= SEARCHES_PER_MINUTE
}

pub(super) async fn search(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<SearchPage>> {
    let auth = state.auth(&headers)?;
    let limit = q.limit.unwrap_or(25);
    if !(1..=50).contains(&limit)
        || q.before.is_some_and(|v| v > i64::MAX as u64)
        || q.q.len() > 256
        || [&q.channel_id, &q.author_id].iter().any(|v| v.as_ref().is_some_and(|v| v.len() > 128))
    {
        return Err(bad("Invalid search, cursor or limit"));
    }
    let query = fts_query(&q.q).ok_or_else(|| bad("Search for one to eight words"))?;
    let db = lock(&state.0.db);
    active_user(&db, &auth.user.id)?;
    if !current(&state, &db)?.community_search() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Community search is turned off for this community",
        ));
    }
    if !allow_search(&auth.user.id) {
        return Err(ApiError::cooldown("search_rate", "Too many searches. Wait a moment and try again", 5_000, None));
    }
    let channels: Vec<String> = match &q.channel_id {
        Some(channel) => {
            channel_access(&db, channel, &auth.user.id, READ)?;
            vec![channel.clone()]
        }
        None => visible_channels(&db, &auth.user.id)?
            .into_iter()
            .filter(|c| c.kind == "text")
            .map(|c| c.id)
            .collect(),
    };
    let mut statement = db.prepare(
        "SELECT m.id FROM message_search s JOIN messages m ON m.id=s.message_id JOIN message_order o ON o.message_id=m.id \
         WHERE message_search MATCH ?1 AND m.channel_id IN (SELECT value FROM json_each(?2)) \
         AND (?3 IS NULL OR m.author_id=?3) \
         AND (?4=0 OR EXISTS(SELECT 1 FROM uploads u WHERE u.message_id=m.id)) \
         AND (?5 IS NULL OR o.sequence<?5) \
         ORDER BY o.sequence DESC LIMIT ?6",
    )?;
    let ids = statement
        .query_map(
            params![
                query,
                serde_json::to_string(&channels)?,
                q.author_id,
                q.has_file.unwrap_or(false),
                q.before,
                limit + 1
            ],
            |r| r.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let more = ids.len() > limit as usize;
    let messages = ids
        .into_iter()
        .take(limit as usize)
        .map(|id| get_message(&db, &id))
        .collect::<ApiResult<Vec<_>>>()?;
    let next_before = if more { messages.last().map(|m| m.sequence) } else { None };
    Ok(Json(SearchPage { messages, next_before }))
}
