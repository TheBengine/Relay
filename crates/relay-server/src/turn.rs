//! Access to a TURN server for hosts whose friends cannot reach them.
//!
//! Two homes behind the same provider often have no direct path, and iroh's free
//! relay is too slow for a shared screen. The Friends service holds the secret of
//! a TURN station of our own (`deploy/turn-station`), or a key for Cloudflare's
//! TURN service, and hands signed-in people a sign-in which lasts a day. The
//! secret stays here.
//!
//! It must never cost money. A sign-in is good for a fixed amount, which the
//! host's helper does not exceed, and all of it is counted before it is handed
//! out: nothing depends on a report that may come late or never. The sum is that
//! of the last 31 days, so it holds whenever the operator's month begins.
//!
//! With Cloudflare the helper is the only one who can stop: there is no limit for a
//! sign-in, and somebody who changed their own Relay could go on. So only people
//! whom the operator names get one, and nobody does by default. A station of our
//! own stops by itself, so there the operator may let everybody in who signs in.
use super::*;
use hmac::{Hmac, Mac};
use relay_protocol::{TurnAnswer, TurnRequest, TurnServer};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Below the 1,000 GB a month which cost nothing.
const MONTHLY_GB: u64 = 900;
/// Below what our own station allows, so that friends change over in peace first.
const OWN_MONTHLY_GB: u64 = 4_000;
const OWN_MOST_GB: u64 = 8_000;
const MOST_GB: u64 = 950;
/// What one sign-in may carry, both ways together.
const GRANT: u64 = 1_000_000_000;
const DAYS: i64 = 31;
const VALID_SECS: u64 = 24 * 60 * 60;
/// Sign-ins one account may ask for within an hour.
const AN_HOUR: usize = 30;
const USED: &str = "turn_used";

#[derive(Clone)]
enum Service {
    Cloudflare { key_id: String, secret: String, api_base: String },
    /// A coturn which shares a secret with us (`use-auth-secret`).
    Own { address: String, secret: String },
}

#[derive(Clone)]
pub struct TurnAccess {
    service: Service,
    monthly_bytes: u64,
    /// Usernames, in lower case.
    people: Vec<String>,
    /// Everybody who signs in, but no guests.
    everybody: bool,
    asked: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl std::fmt::Debug for TurnAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnAccess").field("monthly_bytes", &self.monthly_bytes).finish_non_exhaustive()
    }
}

fn plain(text: &str) -> bool {
    (1..=256).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

impl TurnAccess {
    pub fn cloudflare(key_id: &str, secret: &str, monthly_gb: u64, people: &str) -> Option<Self> {
        let (key_id, secret) = (key_id.trim(), secret.trim());
        let service = Service::Cloudflare { key_id: key_id.into(), secret: secret.into(), api_base: "https://rtc.live.cloudflare.com".into() };
        (plain(key_id) && plain(secret)).then(|| Self::new(service, monthly_gb, people))
    }

    /// `address` is `host:port`, reached over UDP. `people` may be `*`.
    pub fn own(address: &str, secret: &str, monthly_gb: u64, people: &str) -> Option<Self> {
        let (address, secret) = (address.trim(), secret.trim());
        let (host, port) = address.rsplit_once(':')?;
        let service = Service::Own { address: address.into(), secret: secret.into() };
        (plain(host) && port.parse::<u16>().is_ok_and(|port| port > 0) && plain(secret) && secret.len() >= 32).then(|| Self {
            everybody: people.trim() == "*",
            ..Self::new(service, monthly_gb, people)
        })
    }

    fn new(service: Service, monthly_gb: u64, people: &str) -> Self {
        Self {
            service,
            monthly_bytes: monthly_gb.saturating_mul(1_000_000_000),
            people: people.split(',').map(|name| name.trim().to_lowercase()).filter(|name| !name.is_empty()).collect(),
            everybody: false,
            asked: Arc::default(),
        }
    }

    /// Off unless both parts of the key are set. A half or damaged setting is
    /// an error, so nobody believes it is on.
    pub fn from_env() -> Result<Option<Self>, &'static str> {
        Self::from_settings(|name| std::env::var(name).ok().filter(|value: &String| !value.trim().is_empty()))
    }

    fn from_settings(read: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, &'static str> {
        let own = match (read("RELAY_TURN_SERVER"), read("RELAY_TURN_SECRET")) {
            (None, None) => None,
            (Some(address), Some(secret)) => Some((address, secret)),
            _ => return Err("RELAY_TURN_SERVER and RELAY_TURN_SECRET belong together"),
        };
        let cloudflare = match (read("RELAY_TURN_KEY_ID"), read("RELAY_TURN_KEY_TOKEN")) {
            (None, None) => None,
            (Some(key_id), Some(secret)) => Some((key_id, secret)),
            _ => return Err("RELAY_TURN_KEY_ID and RELAY_TURN_KEY_TOKEN belong together"),
        };
        let monthly = |usual, most| match read("RELAY_TURN_MONTHLY_GB") {
            Some(value) => value.trim().parse().ok().filter(|gb: &u64| *gb <= most),
            None => Some(usual),
        };
        let people = read("RELAY_TURN_PEOPLE").unwrap_or_default();
        match (own, cloudflare) {
            (None, None) => Ok(None),
            (Some(_), Some(_)) => Err("Set either RELAY_TURN_SERVER or RELAY_TURN_KEY_ID, not both"),
            (Some((address, secret)), None) => {
                let monthly = monthly(OWN_MONTHLY_GB, OWN_MOST_GB).ok_or("RELAY_TURN_MONTHLY_GB must be a whole number, 8000 at most")?;
                Self::own(&address, &secret, monthly, &people).map(Some).ok_or("RELAY_TURN_SERVER must be host:port and RELAY_TURN_SECRET the station's secret")
            }
            (None, Some((key_id, secret))) => {
                let monthly = monthly(MONTHLY_GB, MOST_GB).ok_or("RELAY_TURN_MONTHLY_GB must be a whole number, 950 at most")?;
                Self::cloudflare(&key_id, &secret, monthly, &people).map(Some).ok_or("RELAY_TURN_KEY_ID or RELAY_TURN_KEY_TOKEN is not valid")
            }
        }
    }

    fn trusts(&self, user: &User) -> bool {
        user.role != "guest" && (self.everybody || self.people.contains(&user.username.to_lowercase()))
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

    /// Whether a grant can be used at all, so that none is counted for a station
    /// that is switched off. Cloudflare says so itself in `fetch`.
    async fn answers(&self) -> bool {
        match &self.service {
            Service::Cloudflare { .. } => true,
            Service::Own { address, .. } => {
                let there = stun_answers(address).await.unwrap_or(false);
                if !there {
                    eprintln!("the TURN station does not answer");
                }
                there
            }
        }
    }

    async fn fetch(&self) -> Option<TurnServer> {
        let (key_id, secret, api_base) = match &self.service {
            Service::Own { address, secret } => return Some(own_sign_in(address, secret, chrono::Utc::now().timestamp())),
            Service::Cloudflare { key_id, secret, api_base } => (key_id, secret, api_base),
        };
        static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
        let client = CLIENT.get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(8))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("TURN HTTP client")
        });
        let response = client
            .post(format!("{}/v1/turn/keys/{}/credentials/generate-ice-servers", api_base, key_id))
            .bearer_auth(secret)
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

/// coturn checks this without asking us: the name says until when it works, and
/// the password is the name signed with the shared secret.
fn own_sign_in(address: &str, secret: &str, now: i64) -> TurnServer {
    let username = format!("{}:{}", now + VALID_SECS as i64, uuid::Uuid::new_v4().simple());
    let mut mac = Hmac::<sha1::Sha1>::new_from_slice(secret.as_bytes()).expect("any length will do");
    mac.update(username.as_bytes());
    TurnServer {
        address: address.into(),
        password: base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes()),
        username,
        valid_secs: VALID_SECS,
        most_bytes: GRANT,
    }
}

/// Asks the station for our own address, which needs no sign-in (RFC 8489).
async fn stun_answers(address: &str) -> std::io::Result<bool> {
    let ask = async {
        let to = tokio::net::lookup_host(address).await?.find(|address| address.is_ipv4());
        let socket = tokio::net::UdpSocket::bind("0.0.0.0:0").await?;
        socket.connect(to.ok_or(std::io::ErrorKind::NotFound)?).await?;
        let mut asked = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42];
        asked.extend_from_slice(&uuid::Uuid::new_v4().as_bytes()[..12]);
        let mut answer = [0; 1500];
        for _ in 0..3 {
            socket.send(&asked).await?;
            if let Ok(size) = tokio::time::timeout(Duration::from_millis(700), socket.recv(&mut answer)).await {
                return Ok(size? >= 20 && answer[..2] == [1, 1] && answer[4..20] == asked[4..]);
            }
        }
        Ok(false)
    };
    tokio::time::timeout(Duration::from_secs(5), ask).await.unwrap_or(Ok(false))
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
        if !turn.answers().await {
            return None;
        }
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
        let mut turn = TurnAccess::cloudflare("test-key", "test-secret", 2, "admin, MEMBER").unwrap();
        let base = fake_cloudflare().await;
        let Service::Cloudflare { api_base, .. } = &mut turn.service else { unreachable!() };
        *api_base = base;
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
        let turn = TurnAccess::cloudflare("k", "s", 1, "").unwrap();
        assert!((0..AN_HOUR).all(|_| turn.may_ask("a")));
        assert!(!turn.may_ask("a") && turn.may_ask("b"));
        assert!(TurnAccess::cloudflare("a/b", "s", 1, "").is_none());
        let temp = tempfile::tempdir().unwrap();
        let app = app(temp.path(), None);
        let admin = signup(&app, "Admin", "").await;
        let (status, _) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn our_own_station_lets_in_who_signs_in_and_costs_nothing_while_it_is_away() {
        let station = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let address = station.local_addr().unwrap().to_string();
        let secret = "s".repeat(64);
        let temp = tempfile::tempdir().unwrap();
        let app = app(temp.path(), TurnAccess::own(&address, &secret, 1, "*"));
        let admin = signup(&app, "Admin", "").await;
        // Silent: no answer, and the only grant is not spent.
        let (status, _) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({})).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        tokio::spawn(async move {
            let mut packet = [0; 100];
            while let Ok((size, from)) = station.recv_from(&mut packet).await {
                packet[..2].copy_from_slice(&[1, 1]);
                station.send_to(&packet[..size], from).await.unwrap();
            }
        });
        let (status, answer) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({})).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!((&answer["server"]["address"], &answer["server"]["most_bytes"]), (&json!(address), &json!(GRANT)));
        let (_, answer) = request(&app, "POST", "/api/turn", Some(&admin.token), json!({})).await;
        assert_eq!(answer, json!({"spent":true}));
    }

    #[test]
    fn the_settings_are_whole_or_an_error() {
        let secret = "s".repeat(64);
        let from = |settings: &[(&str, &str)]| TurnAccess::from_settings(|name| settings.iter().find(|(this, _)| *this == name).map(|(_, value)| value.to_string()));
        let own = [("RELAY_TURN_SERVER", "station.example:3478"), ("RELAY_TURN_SECRET", secret.as_str())];
        let cloudflare = [("RELAY_TURN_KEY_ID", "a"), ("RELAY_TURN_KEY_TOKEN", "b")];
        assert!(from(&[]).unwrap().is_none());
        assert_eq!(from(&own).unwrap().unwrap().monthly_bytes, OWN_MONTHLY_GB * 1_000_000_000);
        assert_eq!(from(&cloudflare).unwrap().unwrap().monthly_bytes, MONTHLY_GB * 1_000_000_000);
        assert!(from(&own[..1]).is_err() && from(&cloudflare[1..]).is_err());
        assert!(from(&[own, cloudflare].concat()).is_err());
        assert!(from(&[("RELAY_TURN_SERVER", "station.example"), own[1]]).is_err());
        assert!(from(&[own[0], ("RELAY_TURN_SECRET", "short")]).is_err());
        for (service, gb, fits) in [(own, "8000", true), (own, "8001", false), (cloudflare, "950", true), (cloudflare, "951", false)] {
            assert_eq!(from(&[service[0], service[1], ("RELAY_TURN_MONTHLY_GB", gb)]).is_ok(), fits, "{gb}");
        }
        // Nobody is let in by default, and Cloudflare never serves everybody.
        let everybody = |service: [(&'static str, &str); 2], people| from(&[service[0], service[1], ("RELAY_TURN_PEOPLE", people)]).unwrap().unwrap().everybody;
        assert!(everybody(own, "*") && !everybody(own, "") && !everybody(cloudflare, "*"));
    }

    #[test]
    fn a_sign_in_for_our_own_station_is_what_coturn_expects() {
        let server = own_sign_in("a:1", "key", 1_700_000_000);
        let (until, _) = server.username.split_once(':').unwrap();
        assert_eq!(until, "1700086400");
        let mut mac = Hmac::<sha1::Sha1>::new_from_slice(b"key").unwrap();
        mac.update(b"The quick brown fox jumps over the lazy dog");
        assert_eq!(base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes()), "3nybhbi3iqa8ino29wqQcBydtNk=");
        assert_eq!(server.password.len(), 28);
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
