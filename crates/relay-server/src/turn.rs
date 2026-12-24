//! Access to a TURN server for hosts whose friends cannot reach them.
//!
//! Two homes behind the same provider often have no direct path, and iroh's free
//! relay is too slow for a shared screen. The Friends service holds a key for
//! Cloudflare's TURN service and hands signed-in people a sign-in which lasts a
//! day. The key stays here.
//!
//! It must never cost money. A sign-in is good for a fixed amount, which the
//! host's helper does not exceed, and all of it is counted before it is handed
//! out: nothing depends on a report that may come late or never. The sum is that
//! of the last 31 days, so it holds whenever the operator's month begins.
//!
//! The helper is the only one who can stop: Cloudflare has no limit for a sign-in,
//! and somebody who changed their own Relay could go on. So only people whom the
//! operator names get one, and nobody does by default.
use super::*;
use relay_protocol::{TurnAnswer, TurnRequest, TurnServer};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Below the 1,000 GB a month which cost nothing.
const MONTHLY_GB: u64 = 900;
const MOST_GB: u64 = 950;
/// What one sign-in may carry, both ways together.
const GRANT: u64 = 1_000_000_000;
const DAYS: i64 = 31;
const VALID_SECS: u64 = 24 * 60 * 60;
/// Sign-ins one account may ask for within an hour.
const AN_HOUR: usize = 30;
const USED: &str = "turn_used";

#[derive(Clone)]
pub struct TurnAccess {
    key_id: String,
    secret: String,
    monthly_bytes: u64,
    /// Usernames, in lower case.
    people: Vec<String>,
    api_base: String,
    asked: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl std::fmt::Debug for TurnAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnAccess").field("monthly_bytes", &self.monthly_bytes).finish_non_exhaustive()
    }
}

impl TurnAccess {
    pub fn new(key_id: &str, secret: &str, monthly_gb: u64, people: &str) -> Option<Self> {
        let (key_id, secret) = (key_id.trim(), secret.trim());
        let plain = |text: &str| (1..=256).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
        (plain(key_id) && plain(secret)).then(|| Self {
            key_id: key_id.into(),
            secret: secret.into(),
            monthly_bytes: monthly_gb.saturating_mul(1_000_000_000),
            people: people.split(',').map(|name| name.trim().to_lowercase()).filter(|name| !name.is_empty()).collect(),
            api_base: "https://rtc.live.cloudflare.com".into(),
            asked: Arc::default(),
        })
    }

    /// Off unless both parts of the key are set. A half or damaged setting is
    /// an error, so nobody believes it is on.
    pub fn from_env() -> Result<Option<Self>, &'static str> {
        let read = |name| std::env::var(name).ok().filter(|value: &String| !value.trim().is_empty());
        let (key_id, secret) = match (read("RELAY_TURN_KEY_ID"), read("RELAY_TURN_KEY_TOKEN")) {
            (None, None) => return Ok(None),
            (Some(key_id), Some(secret)) => (key_id, secret),
            _ => return Err("RELAY_TURN_KEY_ID and RELAY_TURN_KEY_TOKEN belong together"),
        };
        let monthly = match read("RELAY_TURN_MONTHLY_GB") {
            Some(value) => value.trim().parse().ok().filter(|gb| *gb <= MOST_GB).ok_or("RELAY_TURN_MONTHLY_GB must be a whole number, 950 at most")?,
            None => MONTHLY_GB,
        };
        Self::new(&key_id, &secret, monthly, &read("RELAY_TURN_PEOPLE").unwrap_or_default()).map(Some).ok_or("RELAY_TURN_KEY_ID or RELAY_TURN_KEY_TOKEN is not valid")
    }

    fn trusts(&self, user: &User) -> bool {
        user.role != "guest" && self.people.contains(&user.username.to_lowercase())
    }

    fn may_ask(&self, user: &str) -> bool {
        let mut asked = lock(&self.asked);
        asked.retain(|_, times| {
            times.retain(|at| at.elapsed() < Duration::from_secs(3600));
            !times.is_empty()
        });
        let times = asked.entry(user.into()).or_default();
        if times.len() >= AN_HOUR {
            return false;
        }
        times.push(Instant::now());
        true
    }

    async fn fetch(&self) -> Option<TurnServer> {
        static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
        let client = CLIENT.get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(8))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("TURN HTTP client")
        });
        let response = client
            .post(format!("{}/v1/turn/keys/{}/credentials/generate-ice-servers", self.api_base, self.key_id))
            .bearer_auth(&self.secret)
            .json(&serde_json::json!({"ttl":VALID_SECS}))
            .send()
            .await
            .ok()?;
        if !response.status().is_success() || response.content_length().is_some_and(|size| size > 65_536) {
            eprintln!("the TURN service answered {}", response.status());
            return None;
        }
        read_servers(&response.json().await.ok()?)
    }
}

/// The first address over UDP with a sign-in, from an answer made for browsers.
fn read_servers(answer: &serde_json::Value) -> Option<TurnServer> {
    answer["iceServers"].as_array()?.iter().find_map(|server| {
        let address = server["urls"].as_array()?.iter().filter_map(|url| url.as_str()).find_map(|url| {
            let (address, transport) = url.strip_prefix("turn:")?.split_once('?').unwrap_or((url.strip_prefix("turn:")?, "transport=udp"));
            (transport == "transport=udp").then(|| if address.contains(':') { address.to_owned() } else { format!("{address}:3478") })
        })?;
        Some(TurnServer {
            address,
            username: server["username"].as_str()?.into(),
            password: server["credential"].as_str()?.into(),
            valid_secs: VALID_SECS,
            most_bytes: GRANT,
        })
    })
}

/// Counts one more grant, unless the last 31 days would exceed `most` with it.
/// Stored as `day bytes` pairs. What cannot be read counts as spent.
fn reserve(db: &Connection, most: u64) -> rusqlite::Result<bool> {
    let today: i64 = db.query_row("SELECT unixepoch()/86400", [], |r| r.get(0))?;
    let stored: Option<String> = db.query_row("SELECT value FROM metadata WHERE key=?1", [USED], |r| r.get(0)).optional()?;
    let Some(mut days) = stored
        .unwrap_or_default()
        .lines()
        .map(|line| line.split_once(' ').and_then(|(day, bytes)| Some((day.parse().ok()?, bytes.parse().ok()?))))
        .collect::<Option<Vec<(i64, u64)>>>()
    else {
        return Ok(false);
    };
    days.retain(|(day, _)| *day >= today - DAYS);
    let used = days.iter().fold(GRANT, |sum, (_, bytes)| sum.saturating_add(*bytes));
    if used > most {
        return Ok(false);
    }
    match days.iter_mut().find(|(day, _)| *day == today) {
        Some((_, bytes)) => *bytes += GRANT,
        None => days.push((today, GRANT)),
    }
    let text: Vec<String> = days.iter().map(|(day, bytes)| format!("{day} {bytes}")).collect();
    db.execute(
        "INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![USED, text.join("\n")],
    )?;
    Ok(true)
}

impl AppState {
    /// What `access` answers, also for this server's own host.
    pub async fn turn_answer(&self) -> Option<TurnAnswer> {
        let turn = self.0.config.turn.as_ref()?;
        if !reserve(&lock(&self.0.db), turn.monthly_bytes).ok()? {
            return Some(TurnAnswer { spent: true, server: None });
        }
        Some(TurnAnswer { spent: false, server: Some(turn.fetch().await?) })
    }
    pub fn offers_turn(&self) -> bool {
        self.0.config.turn.is_some()
    }
}

/// POST /api/turn
pub(super) async fn access(State(state): State<AppState>, headers: HeaderMap, Json(TurnRequest {}): Json<TurnRequest>) -> ApiResult<(HeaderMap, Json<TurnAnswer>)> {
    let auth = state.auth(&headers)?;
    let turn = state.0.config.turn.as_ref().ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "This server does not offer a TURN server"))?;
    if !turn.trusts(&auth.user) {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "This server offers its TURN server to chosen people only"));
    }
    if !turn.may_ask(&auth.user.id) {
        return Err(ApiError::cooldown("turn_rate_limited", "Too many requests. Try again later.", 600_000, None));
    }
    let answer = state
        .turn_answer()
        .await
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "The TURN service did not answer"))?;
    let mut response = HeaderMap::new();
    response.insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    Ok((response, Json(answer)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{new_invite, request, signup};
    use serde_json::json;

    async fn fake_cloudflare() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new().route(
            "/v1/turn/keys/{key}/credentials/generate-ice-servers",
            post(|headers: HeaderMap, Json(body): Json<serde_json::Value>| async move {
                assert_eq!(headers["authorization"], "Bearer test-secret");
                assert_eq!(body, json!({"ttl":VALID_SECS}));
                (StatusCode::CREATED, Json(json!({"iceServers":[
                    {"urls":["stun:stun.cloudflare.com:3478"]},
                    {"urls":["turn:turn.cloudflare.com:3478?transport=tcp","turn:turn.cloudflare.com:3478?transport=udp"],"username":"u","credential":"c"}
                ]})))
            }),
        );
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    fn app(temp: &std::path::Path, turn: Option<TurnAccess>) -> Router {
        router(AppState::open_with_config(temp, "turn", 0, ServerConfig { turn, ..Default::default() }).unwrap())
    }

    #[tokio::test]
    async fn signed_in_people_get_a_sign_in_until_the_month_is_spent() {
        let temp = tempfile::tempdir().unwrap();
        let mut turn = TurnAccess::new("test-key", "test-secret", 2, "admin, MEMBER").unwrap();
        turn.api_base = fake_cloudflare().await;
        let app = app(temp.path(), Some(turn));
        let admin = signup(&app, "Admin", "").await;
        let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;

        let (status, _) = request(&app, "POST", "/api/turn", None, json!({})).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, answer) = request(&app, "POST", "/api/turn", Some(&member.token), json!({})).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(answer, json!({"spent":false,"server":{"address":"turn.cloudflare.com:3478","username":"u","password":"c","valid_secs":VALID_SECS,"most_bytes":GRANT}}));

        let other = signup(&app, "Other", &new_invite(&app, &admin).await).await;
        let (status, _) = request(&app, "POST", "/api/turn", Some(&other.token), json!({})).await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // Everybody counts together, and the whole grant counts at once: 2 GB are two of them.
        let (_, answer) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({})).await;
        assert_eq!(answer["spent"], false);
        for token in [&admin.token, &member.token] {
            let (_, answer) = request(&app, "POST", "/api/turn", Some(token), json!({})).await;
            assert_eq!(answer, json!({"spent":true}));
        }
    }

    #[tokio::test]
    async fn one_account_cannot_ask_without_end_and_a_server_without_a_key_offers_nothing() {
        let turn = TurnAccess::new("k", "s", 1, "").unwrap();
        assert!((0..AN_HOUR).all(|_| turn.may_ask("a")));
        assert!(!turn.may_ask("a") && turn.may_ask("b"));
        assert!(TurnAccess::new("a/b", "s", 1, "").is_none());
        let temp = tempfile::tempdir().unwrap();
        let app = app(temp.path(), None);
        let admin = signup(&app, "Admin", "").await;
        let (status, _) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn the_last_31_days_never_exceed_the_amount() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL)").unwrap();
        let set = |ago: i64, bytes: u64| {
            db.execute("DELETE FROM metadata", []).unwrap();
            db.execute("INSERT INTO metadata VALUES('turn_used',(unixepoch()/86400-?1)||' '||?2)", params![ago, bytes.to_string()]).unwrap();
        };
        set(31, 9 * GRANT);
        assert!(reserve(&db, 10 * GRANT).unwrap());
        assert!(!reserve(&db, 10 * GRANT).unwrap());
        set(32, 9 * GRANT);
        assert!((0..10).all(|_| reserve(&db, 10 * GRANT).unwrap()));
        assert!(!reserve(&db, 10 * GRANT).unwrap());
        db.execute("UPDATE metadata SET value='damaged'", []).unwrap();
        assert!(!reserve(&db, 10 * GRANT).unwrap());
    }
}
