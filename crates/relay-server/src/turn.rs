//! Access to a TURN server for hosts whose friends cannot reach them.
//!
//! Two homes behind the same provider often have no direct path, and iroh's free
//! relay is too slow for a shared screen. The Friends service holds a key for
//! Cloudflare's TURN service and hands signed-in people a sign-in which lasts a
//! day. The key stays here. What people used is counted, and nothing more is
//! handed out once the month's share is spent.
use super::*;
use relay_protocol::{TurnAnswer, TurnRequest, TurnServer};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Below the 1,000 GB a month which cost nothing.
const MONTHLY_GB: u64 = 900;
const VALID_SECS: u64 = 24 * 60 * 60;
/// Sign-ins one account may ask for within an hour.
const AN_HOUR: usize = 12;
/// More than anybody sends between two reports.
const MOST_AT_ONCE: u64 = 100_000_000_000;
const USED: &str = "turn_used";

#[derive(Clone)]
pub struct TurnAccess {
    key_id: String,
    secret: String,
    monthly_bytes: u64,
    api_base: String,
    asked: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl std::fmt::Debug for TurnAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnAccess").field("monthly_bytes", &self.monthly_bytes).finish_non_exhaustive()
    }
}

impl TurnAccess {
    pub fn new(key_id: &str, secret: &str, monthly_gb: u64) -> Option<Self> {
        let (key_id, secret) = (key_id.trim(), secret.trim());
        let plain = |text: &str| (1..=256).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
        (plain(key_id) && plain(secret)).then(|| Self {
            key_id: key_id.into(),
            secret: secret.into(),
            monthly_bytes: monthly_gb.saturating_mul(1_000_000_000),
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
            Some(value) => value.trim().parse().map_err(|_| "RELAY_TURN_MONTHLY_GB must be a whole number")?,
            None => MONTHLY_GB,
        };
        Self::new(&key_id, &secret, monthly).map(Some).ok_or("RELAY_TURN_KEY_ID or RELAY_TURN_KEY_TOKEN is not valid")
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
        })
    })
}

/// Adds to what was used this month and returns the sum.
fn count(db: &Connection, more: u64) -> rusqlite::Result<u64> {
    let month: String = db.query_row("SELECT strftime('%Y-%m','now')", [], |r| r.get(0))?;
    let stored: Option<String> = db.query_row("SELECT value FROM metadata WHERE key=?1", [USED], |r| r.get(0)).optional()?;
    let before = stored
        .as_deref()
        .and_then(|value| value.split_once(' '))
        .filter(|(of, _)| *of == month)
        .and_then(|(_, bytes)| bytes.parse().ok())
        .unwrap_or(0u64);
    let sum = before.saturating_add(more.min(MOST_AT_ONCE));
    if sum != before {
        db.execute(
            "INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![USED, format!("{month} {sum}")],
        )?;
    }
    Ok(sum)
}

impl AppState {
    /// What `access` answers, also for this server's own host.
    pub async fn turn_answer(&self, request: TurnRequest) -> Option<TurnAnswer> {
        let turn = self.0.config.turn.as_ref()?;
        let used = count(&lock(&self.0.db), request.used_bytes).ok()?;
        if used >= turn.monthly_bytes {
            return Some(TurnAnswer { spent: true, server: None });
        }
        let server = if request.want { Some(turn.fetch().await?) } else { None };
        Some(TurnAnswer { spent: false, server })
    }
    pub fn offers_turn(&self) -> bool {
        self.0.config.turn.is_some()
    }
}

/// POST /api/turn
pub(super) async fn access(State(state): State<AppState>, headers: HeaderMap, Json(request): Json<TurnRequest>) -> ApiResult<(HeaderMap, Json<TurnAnswer>)> {
    let auth = state.auth(&headers)?;
    let turn = state.0.config.turn.as_ref().ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "This server does not offer a TURN server"))?;
    if request.want && !turn.may_ask(&auth.user.id) {
        return Err(ApiError::cooldown("turn_rate_limited", "Too many requests. Try again later.", 600_000, None));
    }
    let answer = state
        .turn_answer(request)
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
        let mut turn = TurnAccess::new("test-key", "test-secret", 2).unwrap();
        turn.api_base = fake_cloudflare().await;
        let app = app(temp.path(), Some(turn));
        let admin = signup(&app, "Admin", "").await;
        let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;

        let (status, _) = request(&app, "POST", "/api/turn", None, json!({"want":true})).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, answer) = request(&app, "POST", "/api/turn", Some(&member.token), json!({"want":true})).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(answer, json!({"spent":false,"server":{"address":"turn.cloudflare.com:3478","username":"u","password":"c","valid_secs":VALID_SECS}}));

        // Everybody's use counts together.
        let (_, answer) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({"used_bytes":1_500_000_000u64})).await;
        assert_eq!(answer, json!({"spent":false}));
        let (_, answer) = request(&app, "POST", "/api/turn", Some(&member.token), json!({"used_bytes":600_000_000u64,"want":true})).await;
        assert_eq!(answer, json!({"spent":true}));
        let (_, answer) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({"want":true})).await;
        assert_eq!(answer, json!({"spent":true}));
    }

    #[tokio::test]
    async fn one_account_cannot_ask_without_end_and_a_server_without_a_key_offers_nothing() {
        let turn = TurnAccess::new("k", "s", 1).unwrap();
        assert!((0..AN_HOUR).all(|_| turn.may_ask("a")));
        assert!(!turn.may_ask("a") && turn.may_ask("b"));
        assert!(TurnAccess::new("a/b", "s", 1).is_none());
        let temp = tempfile::tempdir().unwrap();
        let app = app(temp.path(), None);
        let admin = signup(&app, "Admin", "").await;
        let (status, _) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({"want":true})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn a_new_month_starts_from_nothing() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL); INSERT INTO metadata VALUES('turn_used','2020-01 999')").unwrap();
        assert_eq!(count(&db, 5).unwrap(), 5);
        assert_eq!(count(&db, 6).unwrap(), 11);
        assert_eq!(count(&db, 0).unwrap(), 11);
    }
}
