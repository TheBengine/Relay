//! Signing in to the Relay Friends service with the Relay account, as the
//! classic window's `open_people` and account login do
//! (`account_start_ui.rs`): reopen a saved login when there is one, otherwise
//! `AccountLoginBegin`, check the server's challenge, let the person confirm
//! on the account service's page in their browser, and finish with
//! `AccountLoginFinish`. The people area finds the connected service by its
//! `people-v1` capability in `core.servers()`.
//!
//! Started by itself only to reopen a saved login; the browser page opens
//! only when the person presses "Connect to Friends".

use super::super::{media, Core};
use crate::central_account::{Account, Controller};
use crate::community::SavedCommunity;
use crate::network::{Command, Update};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

enum Step {
    /// `Resume` of a saved login; failure falls back to the button.
    Resuming,
    /// `AccountLoginBegin` sent; the challenge comes next.
    Begun,
    /// The account page is open in the browser.
    Browser(Controller),
    /// `AccountLoginFinish` sent.
    Finishing,
}

struct Attempt {
    url: String,
    request: u64,
    account: Account,
    expected: Option<String>,
    challenge: Option<String>,
    cancel: Arc<AtomicBool>,
    step: Step,
    since: Instant,
}

#[derive(Default)]
struct Friends {
    attempt: Option<Attempt>,
    /// The saved login was tried once this run.
    resumed: bool,
    error: Option<String>,
}

thread_local! {
    static FRIENDS: RefCell<Friends> = RefCell::new(Friends::default());
}

/// What the account panel shows about Friends.
pub(super) enum Status {
    Connected,
    Connecting,
    Failed(String),
    NotConnected,
}

fn people_url() -> Option<String> {
    super::account::with_controller(|controller| controller.provider.as_ref().and_then(|provider| provider.people_url().ok()))
}

fn connected(core: &Core, url: &str) -> bool {
    core.urls.values().any(|known| known == url)
        && core.servers().iter().any(|server| server.capabilities.iter().any(|c| c == "people-v1"))
}

pub(super) fn status(core: &Core) -> Status {
    if people_url().is_some_and(|url| connected(core, &url)) {
        return Status::Connected;
    }
    FRIENDS.with(|friends| {
        let friends = friends.borrow();
        match (&friends.attempt, &friends.error) {
            (Some(_), _) => Status::Connecting,
            (None, Some(error)) => Status::Failed(error.clone()),
            (None, None) => Status::NotConnected,
        }
    })
}

fn saved_server_id(url: &str) -> Option<String> {
    let saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    saved.into_iter().find(|saved| saved.url == url).map(|saved| saved.server_id).filter(|id| !id.is_empty())
}

/// The nonce a Relay server gives for an account login (`challenge_matches`).
fn challenge_matches(nonce: &str, url: &str, server: &str) -> bool {
    let prefix = format!("relay-login-v1:{server}:{:x}:", Sha256::digest(url.trim_end_matches('/').as_bytes()));
    nonce
        .strip_prefix(&prefix)
        .is_some_and(|rest| rest.len() == 43 && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

/// The person pressed "Connect to Friends": open the account page if needed.
pub(super) fn connect(core: &mut Core) -> Result<(), String> {
    let account = super::account::relay_account().ok_or("Sign in to your Relay account first.")?;
    let url = people_url().ok_or("The Friends service address has not been configured.")?;
    if connected(core, &url) {
        return Ok(());
    }
    if FRIENDS.with(|friends| friends.borrow().attempt.is_some()) {
        return Ok(());
    }
    let request = core.request_id();
    let stay = media::prefs_get::<bool>("stay_signed_in").unwrap_or(true);
    let _ = core.send(Command::RememberNextLogins { enabled: stay });
    core.send(Command::AccountLoginBegin {
        authority: None,
        url: url.clone(),
        expected_server_id: saved_server_id(&url),
        invite: Zeroizing::new(String::new()),
        register: true,
        initial_protection: None,
        request_id: request,
    })
    .map_err(|_| "Relay is busy. Try again.".to_string())?;
    FRIENDS.with(|friends| {
        let mut friends = friends.borrow_mut();
        friends.error = None;
        friends.attempt = Some(Attempt {
            url,
            request,
            account,
            expected: None,
            challenge: None,
            cancel: Arc::new(AtomicBool::new(false)),
            step: Step::Begun,
            since: Instant::now(),
        });
    });
    Ok(())
}

pub(super) fn cancel() {
    FRIENDS.with(|friends| {
        if let Some(attempt) = friends.borrow_mut().attempt.take() {
            attempt.cancel.store(true, Ordering::Release);
        }
    });
}

/// Reopen a saved Friends login once the Relay account is signed in.
/// Returns true when what the panel shows may have changed.
pub(super) fn tick(core: &mut Core) -> bool {
    let Some(account) = super::account::relay_account() else {
        let had = FRIENDS.with(|friends| friends.borrow().attempt.is_some());
        cancel();
        return had;
    };
    let Some(url) = people_url() else { return false };
    let resume = FRIENDS.with(|friends| {
        let friends = friends.borrow();
        !friends.resumed && friends.attempt.is_none()
    }) && !connected(core, &url)
        && media::prefs_get::<bool>("stay_signed_in").unwrap_or(true)
        && crate::credential_vault::load(&url).ok().flatten().is_some();
    if resume {
        let request = core.request_id();
        let sent = core.send(Command::Resume { url: url.clone(), expected_server_id: saved_server_id(&url) }).is_ok();
        FRIENDS.with(|friends| {
            let mut friends = friends.borrow_mut();
            friends.resumed = true;
            if sent {
                friends.attempt = Some(Attempt {
                    url: url.clone(),
                    request,
                    account: account.clone(),
                    expected: None,
                    challenge: None,
                    cancel: Arc::new(AtomicBool::new(false)),
                    step: Step::Resuming,
                    since: Instant::now(),
                });
            }
        });
        return true;
    }
    // A different Relay account ends an attempt made for the previous one.
    let stale = FRIENDS.with(|friends| {
        friends.borrow().attempt.as_ref().is_some_and(|a| a.account.issuer != account.issuer || a.account.subject != account.subject)
    });
    // A saved login that does not reopen in time just offers the button.
    let slow = FRIENDS.with(|friends| {
        friends.borrow().attempt.as_ref().is_some_and(|a| matches!(a.step, Step::Resuming) && a.since.elapsed() > Duration::from_secs(30))
    });
    if stale || slow {
        cancel();
        return true;
    }
    // The browser hand-off and its proof.
    let ctx = core.repaint_context().clone();
    let (open, finish, failed) = FRIENDS.with(|friends| {
        let mut friends = friends.borrow_mut();
        let Some(attempt) = friends.attempt.as_mut() else { return (None, None, None) };
        let Step::Browser(browser) = &mut attempt.step else { return (None, None, None) };
        let open = browser.poll();
        if let Some(error) = browser.error {
            return (open, None, Some(error.to_owned()));
        }
        let finish = browser.take_link_proof().map(|proof| Command::AccountLoginFinish {
            authority: None,
            url: attempt.url.clone(),
            expected_server_id: attempt.expected.clone().unwrap_or_default(),
            challenge_id: attempt.challenge.take().unwrap_or_default(),
            proof: proof.id_token,
            cancel: attempt.cancel.clone(),
            request_id: attempt.request,
            local_owner: false,
        });
        if finish.is_some() {
            attempt.step = Step::Finishing;
        }
        (open, finish, None)
    });
    if let Some(url) = open {
        ctx.open_url(eframe::egui::OpenUrl::new_tab(url.as_str()));
    }
    if let Some(error) = failed {
        FRIENDS.with(|friends| {
            let mut friends = friends.borrow_mut();
            friends.attempt = None;
            friends.error = Some(error);
        });
        return true;
    }
    if let Some(command) = finish {
        if core.send(command).is_err() {
            FRIENDS.with(|friends| {
                let mut friends = friends.borrow_mut();
                friends.attempt = None;
                friends.error = Some("Relay is busy. Try again.".into());
            });
        }
        return true;
    }
    false
}

/// Returns true when what the panel shows may have changed.
pub(super) fn on_update(core: &mut Core, update: &Update) -> bool {
    let current = |request: u64, url: &str| {
        FRIENDS.with(|friends| friends.borrow().attempt.as_ref().is_some_and(|a| a.request == request && a.url == url))
    };
    match update {
        Update::AccountLoginChallenge { url, data, request_id, .. } if current(*request_id, url) => {
            let provider = serde_json::from_value::<relay_protocol::AccountProvider>(data["provider"].clone()).ok();
            let server = data["server_id"].as_str().filter(|s| uuid::Uuid::parse_str(s).is_ok()).map(str::to_owned);
            let nonce = data["nonce"].as_str().map(str::to_owned);
            let challenge = data["challenge_id"].as_str().filter(|s| uuid::Uuid::parse_str(s).is_ok()).map(str::to_owned);
            let service = super::account::with_controller(|controller| controller.provider.clone());
            let ctx = core.repaint_context().clone();
            FRIENDS.with(|friends| {
                let mut friends = friends.borrow_mut();
                let Some(attempt) = friends.attempt.as_mut() else { return };
                let valid = match (&provider, &server, &nonce, &challenge, &service) {
                    (Some(provider), Some(server), Some(nonce), Some(_), Some(service)) => {
                        data["people_service"].as_bool() == Some(true)
                            && service.matches(provider)
                            && attempt.expected.as_ref().is_none_or(|e| e == server)
                            && challenge_matches(nonce, url, server)
                    }
                    _ => false,
                };
                if !valid {
                    friends.attempt = None;
                    friends.error = Some("The Friends service identity changed. Check your connection and try again.".into());
                    return;
                }
                let mut browser = Controller::default();
                browser.provider = service;
                browser.start_community(ctx, nonce.unwrap_or_default(), attempt.account.clone());
                attempt.expected = server;
                attempt.challenge = challenge;
                attempt.step = Step::Browser(browser);
            });
            true
        }
        Update::AccountLoginComplete { url, request_id, bootstrap, .. } if current(*request_id, url) => {
            let people = bootstrap.capabilities.iter().any(|c| c == "people-v1");
            FRIENDS.with(|friends| {
                let mut friends = friends.borrow_mut();
                friends.attempt = None;
                friends.error = (!people).then(|| "This address is not the Relay Friends service.".into());
            });
            if !people {
                let _ = core.send(Command::ForgetCommunity { url: url.clone() });
            }
            true
        }
        Update::Connected { url, .. } => {
            let mine = FRIENDS.with(|friends| friends.borrow().attempt.as_ref().is_some_and(|a| &a.url == url && matches!(a.step, Step::Resuming)));
            if mine {
                FRIENDS.with(|friends| friends.borrow_mut().attempt = None);
            }
            mine
        }
        Update::RequestFailed { request_id, error } => {
            let mine = FRIENDS.with(|friends| friends.borrow().attempt.as_ref().is_some_and(|a| a.request == *request_id));
            if mine {
                FRIENDS.with(|friends| {
                    let mut friends = friends.borrow_mut();
                    let resuming = friends.attempt.as_ref().is_some_and(|a| matches!(a.step, Step::Resuming));
                    friends.attempt = None;
                    // A saved login that no longer works just offers the button.
                    if !resuming {
                        friends.error = Some(error.clone());
                    }
                });
            }
            mine
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_challenge_for_this_server_and_address_is_accepted() {
        let server = "c3633165-8177-413e-836a-9e40f8f438de";
        let url = "https://friends.example";
        let digest = format!("{:x}", Sha256::digest(url.as_bytes()));
        let good = format!("relay-login-v1:{server}:{digest}:{}", "a".repeat(43));
        assert!(challenge_matches(&good, url, server));
        assert!(challenge_matches(&good, "https://friends.example/", server));
        assert!(!challenge_matches(&good, "https://other.example", server));
        assert!(!challenge_matches(&good, url, "00000000-0000-0000-0000-000000000000"));
        assert!(!challenge_matches(&format!("relay-login-v1:{server}:{digest}:short"), url, server));
    }
}
