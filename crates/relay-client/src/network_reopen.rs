//! Reopens saved logins next to the community in use. The network part runs
//! on its own thread: a server that is away must not hold up the others.
use super::*;

/// How an attempt to reopen a saved login ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reopen {
    /// Signed in, now or already.
    Open,
    /// The community moved to another address. An ordinary `Resume` checks
    /// the move and follows it.
    Moved,
    /// There is no login to reopen: the server ended it, or none is saved.
    SignIn,
    /// Not now. The saved login is kept.
    Failed(String),
}

pub(super) struct Reopened {
    url: String,
    remembered: crate::credential_vault::RememberedSession,
    result: Result<Answer, String>,
}

enum Answer {
    Moved,
    Session(Box<(Session, Bootstrap, Instant, Option<u64>)>),
}

fn ask(
    http: &Client,
    url: &str,
    remembered: &crate::credential_vault::RememberedSession,
    expected: Option<&str>,
) -> Result<Answer, String> {
    crate::tailscale_connect::ensure_private_connection(url)?;
    if let Some(saved) = &remembered.authority {
        match crate::host_route::find(
            url,
            &saved.pin,
            crate::host_locator::ReadCapability::session(&saved.pin, &remembered.session.token),
        ) {
            Ok(Some(_)) => return Ok(Answer::Moved),
            Ok(None) => {}
            // As in `finish_host_resume`: paused for a move, still this host.
            Err(error) if error == crate::host_route::PAUSED => {}
            Err(error) => return Err(error),
        }
    }
    let answer = resume_remembered(http, url, remembered, expected)?;
    if crate::service_route::prefer(http, url, &answer.0.token, &answer.1).is_err() {
        eprintln!("Iroh unavailable. Keeping the verified HTTPS connection.");
    }
    Ok(Answer::Session(Box::new(answer)))
}

impl Worker {
    pub(super) fn is_open(&self, url: &str) -> bool {
        self.connection.as_ref().is_some_and(|c| c.url == url)
            || self.saved_connections.contains_key(url)
    }

    fn reopen_ended(&self, url: String, outcome: Reopen) {
        self.emit(Update::Reopened { url, outcome });
    }

    /// Answered with `Update::Reopened`, always.
    pub(super) fn begin_reopen(&mut self, url: String, expected: Option<String>) {
        match self.start_reopen(&url, expected) {
            Ok(None) => {}
            Ok(Some(outcome)) => self.reopen_ended(url, outcome),
            Err(error) => self.reopen_ended(url, Reopen::Failed(error)),
        }
    }

    fn start_reopen(
        &mut self,
        url: &str,
        expected: Option<String>,
    ) -> Result<Option<Reopen>, String> {
        if crate::community::normalize_url(url)? != url {
            return Err("The saved server address is invalid.".into());
        }
        if self.is_open(url) {
            return Ok(Some(Reopen::Open));
        }
        self.unencrypted_gate(url)?;
        // This PC's own server is started by RestoreLocal or by opening it,
        // never from here.
        if crate::local_host::is_local_url(url) && !self.local_server_ready() {
            return Err(SERVER_UNREACHABLE.into());
        }
        let Some(remembered) = crate::credential_vault::load(url)? else {
            return Ok(Some(Reopen::SignIn));
        };
        remembered.confirmed_server_id(expected.as_deref())?;
        let http = self.http.clone();
        let done = self.reopened.clone();
        let url = url.to_owned();
        std::thread::Builder::new()
            .name("relay-reopen".into())
            .spawn(move || {
                let result = ask(&http, &url, &remembered, expected.as_deref());
                let _ = done.send(Reopened {
                    url,
                    remembered,
                    result,
                });
            })
            .map_err(|_| "Relay could not start checking this server.")?;
        Ok(None)
    }

    pub(super) fn poll_reopened(&mut self) {
        while let Ok(done) = self.reopened_results.try_recv() {
            let url = done.url.clone();
            let outcome = self.finish_reopen(done).unwrap_or_else(Reopen::Failed);
            self.reopen_ended(url, outcome);
        }
    }

    fn finish_reopen(&mut self, done: Reopened) -> Result<Reopen, String> {
        let Reopened {
            url,
            remembered,
            result,
        } = done;
        // The person signed in there meanwhile.
        if self.is_open(&url) {
            return Ok(Reopen::Open);
        }
        // They signed out, or this login was replaced, while it was checked.
        let saved = crate::credential_vault::load(&url)?;
        if saved.is_none_or(|saved| saved.session.token != remembered.session.token) {
            return Ok(Reopen::SignIn);
        }
        let (session, bootstrap, received, cursor) = match result {
            Ok(Answer::Session(answer)) => *answer,
            Ok(Answer::Moved) => return Ok(Reopen::Moved),
            Err(error) if error == "Sign in again" => {
                let _ = crate::credential_vault::forget(&url);
                self.emit(Update::ConnectionState {
                    url,
                    status: ConnectionStatus::SignInRequired,
                });
                return Ok(Reopen::SignIn);
            }
            Err(error) => return Err(error),
        };
        let (authority, host_key) =
            host_resume::remember_host(&url, &remembered, &session, &bootstrap)?;
        let connection = Connection::signed_in(
            &url,
            &session,
            &bootstrap,
            authority,
            host_key,
            host_resume::aliases(&remembered),
        );
        let stop = Arc::new(AtomicBool::new(false));
        let dirty = Arc::new(AtomicBool::new(false));
        spawn_events_with_alerts(
            url.clone(),
            session.token.clone(),
            dirty.clone(),
            stop.clone(),
            connection.chat.events.clone(),
            self.wake.clone(),
            self.alert_watch(&connection, &bootstrap, received, cursor),
        );
        self.background_retry.remove(&url);
        self.saved_connections.insert(
            url.clone(),
            SavedConnection {
                connection,
                stop,
                dirty,
            },
        );
        self.emit(Update::CommunityBootstrap { url, bootstrap });
        self.publish_communities();
        Ok(Reopen::Open)
    }
}
