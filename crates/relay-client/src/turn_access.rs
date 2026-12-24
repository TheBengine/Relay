//! A TURN server for friends who cannot reach this PC directly.
//!
//! While this PC hosts, the `relay-iroh` helper says when a friend is stuck on
//! iroh's slow relay. The Friends service this person is signed in to then hands
//! out a sign-in for a TURN server, good for a fixed amount. Nothing is asked
//! for while everybody has a direct path.
//!
//! For tests, and for people with a TURN server of their own, a file named in
//! `RELAY_TURN_FILE` replaces the service. It holds one sign-in as JSON
//! (`address`, `username`, `password`, `valid_secs`, `most_bytes`); it is used once and removed.
//! `scripts/turn-signin.py` writes one from a Cloudflare key.
use relay_protocol::{TurnAnswer, TurnRequest, TurnServer, TURN_CAPABILITY, TURN_PATH};
use serde::Deserialize;
use std::{
    sync::{Mutex, Once},
    time::{Duration, Instant},
};

const LOOK: Duration = Duration::from_secs(3);
/// After an answer without a server, or none.
const AGAIN: Duration = Duration::from_secs(300);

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
}

fn ask(service: &Service) -> Option<TurnAnswer> {
    let http = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let response = http
        .post(crate::embedded_network::endpoint(&format!("{}{TURN_PATH}", service.origin)))
        .bearer_auth(&service.session)
        .json(&TurnRequest {})
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    crate::network::read_json(response, 4096).ok()
}

/// Takes the file away before its content is used: it is one grant, and must not
/// allow the same amount again after Relay was started anew.
fn from_file(path: &std::path::Path) -> Option<TurnServer> {
    if std::fs::metadata(path).ok()?.len() > 4096 {
        return None;
    }
    let server = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    std::fs::remove_file(path).ok()?;
    Some(server)
}

/// Called when this PC starts to host. One thread for the life of the program.
pub(crate) fn hosting() {
    WATCHING.call_once(|| {
        let _ = std::thread::Builder::new().name("relay-turn".into()).spawn(|| {
            let mut not_before = Instant::now();
            let file = std::env::var_os("RELAY_TURN_FILE").filter(|path| !path.is_empty()).map(std::path::PathBuf::from);
            loop {
                std::thread::sleep(LOOK);
                let service = SERVICE.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if file.is_none() && service.is_none() {
                    continue;
                }
                let Some((generation, Status { missing: true })) = crate::iroh_route::turn_status::<Status>() else { continue };
                if Instant::now() < not_before {
                    continue;
                }
                let server = match &file {
                    Some(file) => from_file(file),
                    None => service.as_ref().and_then(ask).and_then(|answer| answer.server),
                };
                let helped = server.is_some_and(|server| crate::iroh_route::set_turn_server(&generation, Some(&server)).is_ok());
                if !helped {
                    not_before = Instant::now() + if file.is_some() { LOOK } else { AGAIN };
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
        std::fs::write(&path, r#"{"address":"t:1","username":"u","password":"p","valid_secs":9,"most_bytes":5}"#).unwrap();
        assert_eq!(from_file(&path).unwrap().address, "t:1");
        assert!(from_file(&path).is_none(), "the same amount is not allowed twice");
    }
}
