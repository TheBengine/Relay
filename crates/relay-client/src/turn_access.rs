//! A TURN server for friends who cannot reach this PC directly.
//!
//! While this PC hosts, the `relay-iroh` helper says when a friend is stuck on
//! iroh's slow relay. The Friends service this person is signed in to then hands
//! out a sign-in for a TURN server, and hears how much went through one. Nothing
//! is asked for while everybody has a direct path.
//!
//! For tests, and for people with a TURN server of their own, a file named in
//! `RELAY_TURN_FILE` replaces the service. It holds one sign-in as JSON
//! (`address`, `username`, `password`, `valid_secs`); nothing is counted then.
//! `scripts/turn-signin.py` writes one from a Cloudflare key.
use relay_protocol::{TurnAnswer, TurnRequest, TURN_CAPABILITY, TURN_PATH};
use serde::Deserialize;
use std::{
    sync::{Mutex, Once},
    time::{Duration, Instant},
};

const LOOK: Duration = Duration::from_secs(3);
const REPORT: Duration = Duration::from_secs(600);
/// After an answer without a server, or none.
const AGAIN: Duration = Duration::from_secs(120);

/// The signed-in Friends service. No Debug: it holds a session.
#[derive(Clone, PartialEq, Eq)]
struct Service {
    origin: String,
    session: String,
}

static SERVICE: Mutex<Option<Service>> = Mutex::new(None);
static WATCHING: Once = Once::new();

/// A session was opened. Only the configured Friends service is remembered: a
/// community must not learn when this PC hosts another one.
pub(crate) fn signed_in(origin: &str, session: &str, bootstrap: &relay_protocol::Bootstrap) {
    if !bootstrap.capabilities.iter().any(|c| c == "people-v1") {
        return;
    }
    let configured = crate::central_account::Provider::configured().ok().flatten().and_then(|provider| provider.people_url().ok());
    if configured.as_deref() != Some(origin) {
        return;
    }
    let service = bootstrap
        .capabilities
        .iter()
        .any(|c| c == TURN_CAPABILITY)
        .then(|| Service { origin: origin.into(), session: session.into() });
    *SERVICE.lock().unwrap_or_else(|e| e.into_inner()) = service;
}

#[derive(Deserialize)]
struct Status {
    missing: bool,
    bytes: u64,
}

/// What to do next, apart from the requests themselves.
struct Watch {
    /// Bytes the service has heard of, from the helper with this generation.
    counted: (String, u64),
    reported: Instant,
    not_before: Option<Instant>,
}

impl Watch {
    fn new(now: Instant) -> Self {
        Self { counted: (String::new(), 0), reported: now, not_before: None }
    }
    fn next(&mut self, now: Instant, generation: &str, status: &Status) -> Option<TurnRequest> {
        if self.counted.0 != generation || status.bytes < self.counted.1 {
            self.counted = (generation.into(), 0);
        }
        if self.not_before.is_some_and(|at| now < at) {
            return None;
        }
        let used_bytes = status.bytes - self.counted.1;
        let report = used_bytes > 0 && now.saturating_duration_since(self.reported) >= REPORT;
        (status.missing || report).then_some(TurnRequest { used_bytes, want: status.missing })
    }
    fn answered(&mut self, now: Instant, request: TurnRequest, answer: Option<&TurnAnswer>) {
        if answer.is_some() {
            self.counted.1 += request.used_bytes;
            self.reported = now;
        }
        let helped = answer.is_some_and(|answer| !answer.spent && (answer.server.is_some() || !request.want));
        self.not_before = (!helped).then(|| now + AGAIN);
    }
}

fn ask(service: &Service, request: TurnRequest) -> Option<TurnAnswer> {
    let http = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let response = http
        .post(crate::embedded_network::endpoint(&format!("{}{TURN_PATH}", service.origin)))
        .bearer_auth(&service.session)
        .json(&request)
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    crate::network::read_json(response, 4096).ok()
}

fn from_file(path: &std::path::Path) -> Option<TurnAnswer> {
    if std::fs::metadata(path).ok()?.len() > 4096 {
        return None;
    }
    let server = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    Some(TurnAnswer { spent: false, server: Some(server) })
}

/// Called when this PC starts to host. One thread for the life of the program.
pub(crate) fn hosting() {
    WATCHING.call_once(|| {
        let _ = std::thread::Builder::new().name("relay-turn".into()).spawn(|| {
            let mut watch = Watch::new(Instant::now());
            let file = std::env::var_os("RELAY_TURN_FILE").filter(|path| !path.is_empty()).map(std::path::PathBuf::from);
            loop {
                std::thread::sleep(LOOK);
                let service = SERVICE.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if file.is_none() && service.is_none() {
                    continue;
                }
                let Some((generation, status)) = crate::iroh_route::turn_status::<Status>() else { continue };
                let Some(request) = watch.next(Instant::now(), &generation, &status) else { continue };
                let answer = match &file {
                    Some(file) => from_file(file),
                    None => service.as_ref().and_then(|service| ask(service, request)),
                };
                watch.answered(Instant::now(), request, answer.as_ref());
                if let Some(answer) = answer.filter(|answer| answer.spent || answer.server.is_some()) {
                    let _ = crate::iroh_route::set_turn_server(&generation, answer.server.as_ref());
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_can_come_from_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("turn.json");
        assert!(from_file(&path).is_none());
        std::fs::write(&path, "{").unwrap();
        assert!(from_file(&path).is_none());
        std::fs::write(&path, r#"{"address":"t:1","username":"u","password":"p","valid_secs":9}"#).unwrap();
        assert_eq!(from_file(&path).unwrap().server.unwrap().address, "t:1");
    }

    #[test]
    fn it_asks_when_a_friend_is_stuck_and_counts_every_byte_once() {
        let start = Instant::now();
        let mut watch = Watch::new(start);
        let status = |missing, bytes| Status { missing, bytes };
        assert_eq!(watch.next(start, "a", &status(false, 0)), None);
        let request = watch.next(start, "a", &status(true, 0)).unwrap();
        assert_eq!(request, TurnRequest { used_bytes: 0, want: true });
        // No answer: it waits, and then asks again.
        watch.answered(start, request, None);
        assert_eq!(watch.next(start + LOOK, "a", &status(true, 0)), None);
        assert!(watch.next(start + AGAIN, "a", &status(true, 0)).is_some());
        let server = relay_protocol::TurnServer { address: "t:1".into(), username: "u".into(), password: "p".into(), valid_secs: 9 };
        watch.answered(start, request, Some(&TurnAnswer { spent: false, server: Some(server) }));

        assert_eq!(watch.next(start + LOOK, "a", &status(false, 700)), None);
        let later = start + REPORT;
        let request = watch.next(later, "a", &status(false, 700)).unwrap();
        assert_eq!(request, TurnRequest { used_bytes: 700, want: false });
        watch.answered(later, request, Some(&TurnAnswer { spent: false, server: None }));
        assert_eq!(watch.next(later + REPORT, "a", &status(false, 900)).unwrap().used_bytes, 200);
        // A helper which started again counts from nothing.
        assert_eq!(watch.next(later + REPORT, "b", &status(false, 50)).unwrap().used_bytes, 50);
    }
}
