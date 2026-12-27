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
//! With both, the host measures which one is best from where it is, and gets a
//! sign-in for that one, or for the other when it is spent or away. Each has its
//! own count.
//!
//! With Cloudflare the helper is the only one who can stop: there is no limit for a
//! sign-in, and somebody who changed their own Relay could go on. So only people
//! whom the operator names get one, and nobody does by default. A station of our
//! own stops by itself, so there the operator may let everybody in who signs in,
//! and each person gets a part of the amount only. A changed Relay can exceed that
//! part too until its sign-in ends, but not what the station allows in all.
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
/// One person gets this part of our own station's amount, so that nobody can
/// use it up for all. 400 GB are over 100 hours of a shared screen.
const PERSONS: u64 = 10;
const DAYS: i64 = 31;
const VALID_SECS: u64 = 24 * 60 * 60;
/// Sign-ins one account may ask for within an hour.
const AN_HOUR: usize = 30;
const USED: &str = "turn_used";
const USED_CLOUDFLARE: &str = "turn_used_cloudflare";
const CLOUDFLARE: &str = "turn.cloudflare.com:3478";

#[derive(Clone)]
enum Service {
    Cloudflare { key_id: String, secret: String, api_base: String },
    /// A coturn which shares a secret with us (`use-auth-secret`).
    Own { address: String, secret: String },
}

#[derive(Clone)]
struct Station {
    service: Service,
    monthly_bytes: u64,
    /// The most one person gets of it.
    person_bytes: u64,
    /// Usernames, in lower case.
    people: Vec<String>,
    /// Everybody who signs in, but no guests.
    everybody: bool,
}

/// One station or two, the one that is preferred when they are alike first.
#[derive(Clone)]
pub struct TurnAccess {
    stations: Vec<Station>,
    asked: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl std::fmt::Debug for TurnAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnAccess").field("stations", &self.stations.len()).finish_non_exhaustive()
    }
}

fn plain(text: &str) -> bool {
    (1..=256).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

impl TurnAccess {
    pub fn cloudflare(key_id: &str, secret: &str, monthly_gb: u64, people: &str) -> Option<Self> {
        let (key_id, secret) = (key_id.trim(), secret.trim());
        let service = Service::Cloudflare { key_id: key_id.into(), secret: secret.into(), api_base: "https://rtc.live.cloudflare.com".into() };
        (plain(key_id) && plain(secret)).then(|| Self::one(Station::new(service, monthly_gb, people)))
    }

    /// `address` is `host:port`, reached over UDP. `people` may be `*`.
    pub fn own(address: &str, secret: &str, monthly_gb: u64, people: &str) -> Option<Self> {
        let (address, secret) = (address.trim(), secret.trim());
        let (host, port) = address.rsplit_once(':')?;
        let service = Service::Own { address: address.into(), secret: secret.into() };
        (plain(host) && port.parse::<u16>().is_ok_and(|port| port > 0) && plain(secret) && secret.len() >= 32).then(|| {
            Self::one(Station { everybody: people.trim() == "*", ..Station::new(service, monthly_gb, people) })
        })
    }

    fn one(station: Station) -> Self {
        Self { stations: vec![station], asked: Arc::default() }
    }

    /// Offers the stations of `other` too, after its own.
    pub fn and(mut self, other: Self) -> Self {
        self.stations.extend(other.stations);
        self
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
        let whole = |name: &str, most| match read(name) {
            Some(value) => value.trim().parse().ok().filter(|gb: &u64| *gb <= most).map(Some).ok_or(()),
            None => Ok(None),
        };
        let people = read("RELAY_TURN_PEOPLE");
        let alone = own.is_none();
        let own = match own {
            None => None,
            Some((address, secret)) => {
                let monthly = whole("RELAY_TURN_MONTHLY_GB", OWN_MOST_GB).map_err(|()| "RELAY_TURN_MONTHLY_GB must be a whole number, 8000 at most")?;
                Some(
                    Self::own(&address, &secret, monthly.unwrap_or(OWN_MONTHLY_GB), people.as_deref().unwrap_or_default())
                        .ok_or("RELAY_TURN_SERVER must be host:port and RELAY_TURN_SECRET the station's secret")?,
                )
            }
        };
        let cloudflare = match cloudflare {
            None => None,
            Some((key_id, secret)) => {
                // Without a station of our own the general settings are about this one.
                let mut monthly = whole("RELAY_TURN_KEY_MONTHLY_GB", MOST_GB).map_err(|()| "RELAY_TURN_KEY_MONTHLY_GB must be a whole number, 950 at most")?;
                if monthly.is_none() && alone {
                    monthly = whole("RELAY_TURN_MONTHLY_GB", MOST_GB).map_err(|()| "RELAY_TURN_MONTHLY_GB must be a whole number, 950 at most")?;
                }
                let people = read("RELAY_TURN_KEY_PEOPLE").or(people.filter(|_| alone)).unwrap_or_default();
                Some(Self::cloudflare(&key_id, &secret, monthly.unwrap_or(MONTHLY_GB), &people).ok_or("RELAY_TURN_KEY_ID or RELAY_TURN_KEY_TOKEN is not valid")?)
            }
        };
        Ok(match (own, cloudflare) {
            (Some(own), Some(cloudflare)) => Some(own.and(cloudflare)),
            (own, cloudflare) => own.or(cloudflare),
        })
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

}

impl Station {
    fn new(service: Service, monthly_gb: u64, people: &str) -> Self {
        Self {
            person_bytes: match service {
                // Only people whom the operator trusts.
                Service::Cloudflare { .. } => u64::MAX,
                Service::Own { .. } => (monthly_gb / PERSONS).max(1).saturating_mul(1_000_000_000),
            },
            service,
            monthly_bytes: monthly_gb.saturating_mul(1_000_000_000),
            people: people.split(',').map(|name| name.trim().to_lowercase()).filter(|name| !name.is_empty()).collect(),
            everybody: false,
        }
    }

    fn trusts(&self, user: &User) -> bool {
        user.role != "guest" && (self.everybody || self.people.contains(&user.username.to_lowercase()))
    }

    fn address(&self) -> &str {
        match &self.service {
            Service::Cloudflare { .. } => CLOUDFLARE,
            Service::Own { address, .. } => address,
        }
    }

    fn used(&self) -> &'static str {
        match &self.service {
            Service::Cloudflare { .. } => USED_CLOUDFLARE,
            Service::Own { .. } => USED,
        }
    }

    fn used_by(&self, user: &str) -> String {
        format!("{}:{user}", self.used())
    }

    /// Whether `user`, or this server's own host, can have one more grant.
    fn has_left(&self, db: &Connection, user: Option<&str>) -> bool {
        let left = |key: &str, most| matches!(handed_out(db, key), Ok((_, Some(days))) if fits(&days, most));
        left(self.used(), self.monthly_bytes) && user.is_none_or(|user| left(&self.used_by(user), self.person_bytes))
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
                .timeout(Duration::from_secs(5))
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

/// Days since 1970, and the bytes handed out on each.
type Days = Vec<(i64, u64)>;

/// What was handed out in the last 31 days, as `day bytes` pairs. None when it
/// cannot be read, which counts as spent.
fn handed_out(db: &Connection, key: &str) -> rusqlite::Result<(i64, Option<Days>)> {
    let today: i64 = db.query_row("SELECT unixepoch()/86400", [], |r| r.get(0))?;
    let stored: Option<String> = db.query_row("SELECT value FROM metadata WHERE key=?1", [key], |r| r.get(0)).optional()?;
    let days = stored
        .unwrap_or_default()
        .lines()
        .map(|line| line.split_once(' ').and_then(|(day, bytes)| Some((day.parse().ok()?, bytes.parse().ok()?))))
        .collect::<Option<Days>>()
        .map(|days| days.into_iter().filter(|(day, _)| *day >= today - DAYS).collect());
    Ok((today, days))
}

fn fits(days: &[(i64, u64)], most: u64) -> bool {
    days.iter().fold(GRANT, |sum, (_, bytes)| sum.saturating_add(*bytes)) <= most
}

fn store(db: &Connection, key: &str, days: &[(i64, u64)]) -> rusqlite::Result<()> {
    let text: Vec<String> = days.iter().map(|(day, bytes)| format!("{day} {bytes}")).collect();
    db.execute(
        "INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, text.join("\n")],
    )?;
    Ok(())
}

/// Counts one more grant, unless the last 31 days would exceed `most` with it.
fn reserve(db: &Connection, key: &str, most: u64) -> rusqlite::Result<bool> {
    let (today, Some(mut days)) = handed_out(db, key)? else { return Ok(false) };
    if !fits(&days, most) {
        return Ok(false);
    }
    match days.iter_mut().find(|(day, _)| *day == today) {
        Some((_, bytes)) => *bytes += GRANT,
        None => days.push((today, GRANT)),
    }
    store(db, key, &days)?;
    Ok(true)
}

/// Counts one more grant for the station and, if somebody asks, for them. Both
/// or none.
fn reserve_for(db: &Connection, station: &Station, user: Option<&str>) -> rusqlite::Result<bool> {
    if let Some(user) = user {
        forget_old(db)?;
        if !reserve(db, &station.used_by(user), station.person_bytes)? {
            return Ok(false);
        }
    }
    let counted = reserve(db, station.used(), station.monthly_bytes)?;
    if let Some(user) = user.filter(|_| !counted) {
        release(db, &station.used_by(user))?;
    }
    Ok(counted)
}

/// Who asked is not kept longer than it counts.
fn forget_old(db: &Connection) -> rusqlite::Result<()> {
    let mut found = db.prepare("SELECT key FROM metadata WHERE key GLOB 'turn_used*:*'")?;
    let keys: Vec<String> = found.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for key in keys {
        if matches!(handed_out(db, &key)?, (_, Some(days)) if days.is_empty()) {
            db.execute("DELETE FROM metadata WHERE key=?1", [key])?;
        }
    }
    Ok(())
}

/// Takes one grant of the newest day back which nobody got.
fn release(db: &Connection, key: &str) -> rusqlite::Result<()> {
    let (_, Some(mut days)) = handed_out(db, key)? else { return Ok(()) };
    if let Some((_, bytes)) = days.iter_mut().max_by_key(|(day, _)| *day) {
        *bytes = bytes.saturating_sub(GRANT);
    }
    store(db, key, &days)
}

impl AppState {
    /// The stations with something left, for `user` or for this server's own host.
    fn turn_stations(&self, user: Option<&User>) -> Vec<Station> {
        let Some(turn) = &self.0.config.turn else { return Vec::new() };
        let db = lock(&self.0.db);
        turn.stations
            .iter()
            .filter(|station| user.is_none_or(|user| station.trusts(user)))
            .filter(|station| station.has_left(&db, user.map(|user| user.id.as_str())))
            .cloned()
            .collect()
    }

    /// A sign-in for the station `wanted`, or for the next one that has something
    /// left and answers. None when none of them answers.
    async fn turn_answer(&self, user: Option<&User>, wanted: Option<&str>) -> Option<TurnAnswer> {
        let mut stations = self.turn_stations(user);
        let user = user.map(|user| user.id.as_str());
        stations.sort_by_key(|station| Some(station.address()) != wanted);
        let mut spent = true;
        for station in stations {
            if !station.answers().await {
                spent = false;
                continue;
            }
            // Counted first: whatever happens next, it is never too little.
            if !reserve_for(&lock(&self.0.db), &station, user).unwrap_or(false) {
                continue;
            }
            if let Some(server) = station.fetch().await {
                return Some(TurnAnswer { spent: false, server: Some(server), stations: Vec::new() });
            }
            {
                let db = lock(&self.0.db);
                let _ = release(&db, station.used());
                if let Some(user) = user {
                    let _ = release(&db, &station.used_by(user));
                }
            }
            spent = false;
        }
        spent.then(|| TurnAnswer { spent: true, server: None, stations: Vec::new() })
    }

    /// For this server's own host: `in_use` only needs to go on, and one that has
    /// just `failed` is not tried again at once.
    pub async fn turn_for_own_host(&self, in_use: Option<String>, failed: Option<String>) -> Option<TurnServer> {
        let wanted = match in_use {
            Some(station) => Some(station),
            None => {
                let stations: Vec<String> = self.turn_stations(None).iter().map(|station| station.address().to_owned()).collect();
                tokio::task::spawn_blocking(move || relay_protocol::stations::best(&stations, failed.as_deref())).await.ok()?
            }
        };
        self.turn_answer(None, wanted.as_deref()).await?.server
    }
    pub fn offers_turn(&self) -> bool {
        self.0.config.turn.is_some()
    }
}

/// POST /api/turn
pub(super) async fn access(State(state): State<AppState>, headers: HeaderMap, Json(asked): Json<TurnRequest>) -> ApiResult<(HeaderMap, Json<TurnAnswer>)> {
    let auth = state.auth(&headers)?;
    let turn = state.0.config.turn.as_ref().ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "This server does not offer a TURN server"))?;
    if !turn.stations.iter().any(|station| station.trusts(&auth.user)) {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "This server offers its TURN server to chosen people only"));
    }
    let mut response = HeaderMap::new();
    response.insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    if asked.choices {
        let stations: Vec<String> = state.turn_stations(Some(&auth.user)).iter().map(|station| station.address().to_owned()).collect();
        return Ok((response, Json(TurnAnswer { spent: stations.is_empty(), server: None, stations })));
    }
    if !turn.may_ask(&auth.user.id) {
        return Err(ApiError::cooldown("turn_rate_limited", "Too many requests. Try again later.", 600_000, None));
    }
    let answer = state
        .turn_answer(Some(&auth.user), asked.station.as_deref())
        .await
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "The TURN service did not answer"))?;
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
        let Service::Cloudflare { api_base, .. } = &mut turn.stations[0].service else { unreachable!() };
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

    #[tokio::test]
    async fn a_host_chooses_between_two_stations_and_gets_the_other_when_its_own_is_spent() {
        let station = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let address = station.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            let mut packet = [0; 100];
            while let Ok((size, from)) = station.recv_from(&mut packet).await {
                packet[..2].copy_from_slice(&[1, 1]);
                station.send_to(&packet[..size], from).await.unwrap();
            }
        });
        let mut cloudflare = TurnAccess::cloudflare("test-key", "test-secret", 1, "admin").unwrap();
        let base = fake_cloudflare().await;
        let Service::Cloudflare { api_base, .. } = &mut cloudflare.stations[0].service else { unreachable!() };
        *api_base = base;
        let turn = TurnAccess::own(&address, &"s".repeat(64), 20, "*").unwrap().and(cloudflare);
        let temp = tempfile::tempdir().unwrap();
        let app = app(temp.path(), Some(turn));
        let admin = signup(&app, "Admin", "").await;
        let member = signup(&app, "Member", &new_invite(&app, &admin).await).await;
        let ask = |token: String, body: serde_json::Value| {
            let app = app.clone();
            async move { request(&app, "POST", "/api/turn", Some(&token), body).await.1 }
        };
        let choices = json!({"choices":true});
        // Asking for the choices costs nothing, and only those named hear of Cloudflare.
        for _ in 0..AN_HOUR + 5 {
            assert_eq!(ask(admin.token.clone(), choices.clone()).await, json!({"spent":false,"stations":[address, CLOUDFLARE]}));
        }
        assert_eq!(ask(member.token.clone(), choices.clone()).await["stations"], json!([address]));
        let wanted = json!({"station":CLOUDFLARE});
        assert_eq!(ask(member.token.clone(), wanted.clone()).await["server"]["address"], json!(address), "not for them");
        assert_eq!(ask(admin.token.clone(), wanted.clone()).await["server"]["address"], CLOUDFLARE);
        // Cloudflare is spent: it is no choice any more, and ours comes instead.
        assert_eq!(ask(admin.token.clone(), choices.clone()).await["stations"], json!([address]));
        // Two of ours are one person's part of 20 GB; others still get theirs.
        for _ in 0..2 {
            assert_eq!(ask(admin.token.clone(), wanted.clone()).await["server"]["address"], json!(address));
        }
        assert_eq!(ask(member.token.clone(), choices.clone()).await["stations"], json!([address]));
        assert_eq!(ask(admin.token.clone(), wanted).await, json!({"spent":true}));
        assert_eq!(ask(admin.token.clone(), choices).await, json!({"spent":true}));
    }

    #[test]
    fn the_settings_are_whole_or_an_error() {
        let secret = "s".repeat(64);
        let from = |settings: &[(&str, &str)]| TurnAccess::from_settings(|name| settings.iter().find(|(this, _)| *this == name).map(|(_, value)| value.to_string()));
        let own = [("RELAY_TURN_SERVER", "station.example:3478"), ("RELAY_TURN_SECRET", secret.as_str())];
        let cloudflare = [("RELAY_TURN_KEY_ID", "a"), ("RELAY_TURN_KEY_TOKEN", "b")];
        assert!(from(&[]).unwrap().is_none());
        assert_eq!(from(&own).unwrap().unwrap().stations[0].monthly_bytes, OWN_MONTHLY_GB * 1_000_000_000);
        assert_eq!(from(&cloudflare).unwrap().unwrap().stations[0].monthly_bytes, MONTHLY_GB * 1_000_000_000);
        assert!(from(&own[..1]).is_err() && from(&cloudflare[1..]).is_err());
        // Both: our own first. The general settings are about that one, so nobody
        // comes to Cloudflare who was not named for it.
        let both = |more: &[(&'static str, &'static str)]| from(&[&own[..], &cloudflare[..], more].concat());
        let two = both(&[("RELAY_TURN_PEOPLE", "*"), ("RELAY_TURN_MONTHLY_GB", "8000")]).unwrap().unwrap().stations;
        assert_eq!(two.iter().map(Station::address).collect::<Vec<_>>(), ["station.example:3478", CLOUDFLARE]);
        assert_eq!(two[1].monthly_bytes, MONTHLY_GB * 1_000_000_000);
        assert!(two[0].everybody && !two[1].everybody && two[1].people.is_empty());
        let two = both(&[("RELAY_TURN_KEY_PEOPLE", "Ann, bo"), ("RELAY_TURN_KEY_MONTHLY_GB", "3")]).unwrap().unwrap().stations;
        assert_eq!((two[1].people.len(), two[1].monthly_bytes, two[0].people.len()), (2, 3_000_000_000, 0));
        assert!(both(&[("RELAY_TURN_KEY_MONTHLY_GB", "951")]).is_err());
        assert!(from(&[("RELAY_TURN_SERVER", "station.example"), own[1]]).is_err());
        assert!(from(&[own[0], ("RELAY_TURN_SECRET", "short")]).is_err());
        for (service, gb, fits) in [(own, "8000", true), (own, "8001", false), (cloudflare, "950", true), (cloudflare, "951", false)] {
            assert_eq!(from(&[service[0], service[1], ("RELAY_TURN_MONTHLY_GB", gb)]).is_ok(), fits, "{gb}");
        }
        // Nobody is let in by default, and Cloudflare never serves everybody.
        let everybody = |service: [(&'static str, &str); 2], people| from(&[service[0], service[1], ("RELAY_TURN_PEOPLE", people)]).unwrap().unwrap().stations[0].everybody;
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
    fn one_person_cannot_use_up_our_own_station() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL)").unwrap();
        let station = TurnAccess::own("a.example:1", &"s".repeat(32), 30, "*").unwrap().stations.remove(0);
        assert!((0..3).all(|_| reserve_for(&db, &station, Some("ann")).unwrap()), "a tenth of 30 GB");
        assert!(!station.has_left(&db, Some("ann")) && !reserve_for(&db, &station, Some("ann")).unwrap());
        assert!(station.has_left(&db, Some("bo")) && station.has_left(&db, None));
        // What was refused does not count for anybody.
        assert!((0..27).all(|_| reserve_for(&db, &station, None).unwrap()));
        assert!(!reserve_for(&db, &station, Some("bo")).unwrap());
        db.execute("UPDATE metadata SET value=(unixepoch()/86400-40)||' 5' WHERE key='turn_used:ann'", []).unwrap();
        db.execute("DELETE FROM metadata WHERE key='turn_used'", []).unwrap();
        assert!((0..3).all(|_| reserve_for(&db, &station, Some("bo")).unwrap()));
        let keys: i64 = db.query_row("SELECT count(*) FROM metadata WHERE key='turn_used:ann'", [], |r| r.get(0)).unwrap();
        assert_eq!(keys, 0, "old ones are forgotten");
        let own = |gb| TurnAccess::own("a.example:1", &"s".repeat(32), gb, "*").unwrap().stations[0].person_bytes;
        assert_eq!((own(OWN_MONTHLY_GB), own(1)), (400 * GRANT, GRANT));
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
        assert!(reserve(&db, USED, 10 * GRANT).unwrap());
        assert!(!reserve(&db, USED, 10 * GRANT).unwrap());
        set(32, 9 * GRANT);
        assert!((0..10).all(|_| reserve(&db, USED, 10 * GRANT).unwrap()));
        assert!(!reserve(&db, USED, 10 * GRANT).unwrap());
        // One that nobody got is given back, once.
        release(&db, USED).unwrap();
        assert!(reserve(&db, USED, 10 * GRANT).unwrap() && !reserve(&db, USED, 10 * GRANT).unwrap());
        assert!(reserve(&db, USED_CLOUDFLARE, GRANT).unwrap(), "each has its own count");
        db.execute("UPDATE metadata SET value='damaged'", []).unwrap();
        assert!(!reserve(&db, USED, 10 * GRANT).unwrap());
    }
}
