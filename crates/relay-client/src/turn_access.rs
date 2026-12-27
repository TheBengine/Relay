//! A TURN server for friends who cannot reach this PC directly.
//!
//! While this PC hosts, the `relay-iroh` helper says when a friend is stuck on
//! iroh's slow relay. The Friends service this person is signed in to then hands
//! out a sign-in for a TURN server, good for a fixed amount. Nothing is asked
//! for while everybody has a direct path. When the service has several stations,
//! this PC measures which one is best from here, and asks for that one.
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
    /// The station in use: it only needs to go on.
    #[serde(default)]
    station: Option<String>,
}

/// A station which was handed out this recently and is missing again did not
/// work from here, although it answered.
const FAILED: Duration = Duration::from_secs(60);

/// Which station to ask for, if the service has any choice.
fn choose(service: &Service, status: Status, last: &Option<(String, Instant)>) -> Option<TurnServer> {
    let request = |request: &TurnRequest| ask(service, request);
    if status.station.is_some() {
        return request(&TurnRequest { station: status.station, ..Default::default() })?.server;
    }
    let choices = request(&TurnRequest { choices: true, ..Default::default() })?;
    if choices.server.is_some() || choices.stations.is_empty() {
        // An older service hands one out at once.
        return choices.server;
    }
    let failed = last.as_ref().filter(|(_, at)| at.elapsed() < FAILED).map(|(station, _)| station.as_str());
    let station = relay_protocol::stations::best(&choices.stations, failed);
    request(&TurnRequest { station, ..Default::default() })?.server
}

fn ask(service: &Service, request: &TurnRequest) -> Option<TurnAnswer> {
    let http = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let response = http
        .post(crate::embedded_network::endpoint(&format!("{}{TURN_PATH}", service.origin)))
        .bearer_auth(&service.session)
        .json(request)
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
            let mut last = None;
            let file = std::env::var_os("RELAY_TURN_FILE").filter(|path| !path.is_empty()).map(std::path::PathBuf::from);
            loop {
                std::thread::sleep(LOOK);
                let service = SERVICE.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if file.is_none() && service.is_none() {
                    continue;
                }
                let Some((generation, status)) = crate::iroh_route::turn_status::<Status>().filter(|(_, status)| status.missing) else { continue };
                if Instant::now() < not_before {
                    continue;
                }
                let server = match &file {
                    Some(file) => from_file(file),
                    None => service.as_ref().and_then(|service| choose(service, status, &last)),
                };
                last = server.as_ref().map(|server| (server.address.clone(), Instant::now()));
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

    /// Answers one request after the other and hands over what was asked.
    fn service(answers: Vec<serde_json::Value>) -> (Service, std::sync::mpsc::Receiver<serde_json::Value>) {
        use std::io::{BufRead, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (tell, asked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for answer in answers {
                let mut stream = std::io::BufReader::new(listener.accept().unwrap().0);
                let (mut line, mut length) = (String::new(), 0);
                while stream.read_line(&mut line).unwrap() > 2 {
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    line.clear();
                }
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                tell.send(serde_json::from_slice(&body).unwrap()).unwrap();
                let answer = answer.to_string();
                write!(stream.get_mut(), "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            }
        });
        (Service { origin, session: "s".into() }, asked)
    }

    #[test]
    fn this_pc_asks_for_the_station_that_answers_it_best() {
        use serde_json::json;
        let station = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let (good, bad) = (station.local_addr().unwrap().to_string(), silent.local_addr().unwrap().to_string());
        std::thread::spawn(move || {
            let mut packet = [0; 100];
            while let Ok((size, from)) = station.recv_from(&mut packet) {
                packet[..2].copy_from_slice(&[1, 1]);
                let _ = station.send_to(&packet[..size], from);
            }
        });
        let server = |address: &str| json!({"spent":false,"server":{"address":address,"username":"u","password":"p","valid_secs":9,"most_bytes":5}});
        let choices = json!({"spent":false,"stations":[bad, good]});
        let status = |station: Option<&str>| Status { missing: true, station: station.map(str::to_owned) };

        let (service_, asked) = service(vec![choices.clone(), server(&good)]);
        assert_eq!(choose(&service_, status(None), &None).unwrap().address, good);
        assert_eq!(asked.iter().collect::<Vec<_>>(), [json!({"choices":true}), json!({"station":good})]);
        // It answers, and still did not work a moment ago.
        let (service_, asked) = service(vec![choices, server(&bad)]);
        choose(&service_, status(None), &Some((good.clone(), Instant::now()))).unwrap();
        assert_eq!(asked.iter().last().unwrap(), json!({"station":bad}));
        // One in use goes on without a measurement.
        let (service_, asked) = service(vec![server(&bad)]);
        choose(&service_, status(Some(&bad)), &None).unwrap();
        assert_eq!(asked.iter().collect::<Vec<_>>(), [json!({"station":bad})]);
        // A service of Relay 2.2.0 hands one out at once; one that is spent has none.
        let (service_, asked) = service(vec![server(&good), json!({"spent":true})]);
        assert_eq!(choose(&service_, status(None), &None).unwrap().address, good);
        assert!(choose(&service_, status(None), &None).is_none());
        assert_eq!(asked.iter().count(), 2);
    }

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
