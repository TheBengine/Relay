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
//!
//! The same steps sign in to a community with the Relay account (egui
//! `begin_account_login` for a server): `account_login` uses a second slot,
//! so a Friends sign-in and a community sign-in never replace each other.
//! The dialog that asked sees the result as `Update::AccountLoginComplete`.

use super::super::{media, Core};
use crate::central_account::{Account, Controller};
use crate::community::SavedCommunity;
use crate::network::{Command, Update};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::LocalKey;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

enum Step {
    /// `Resume` of a saved login; failure falls back to the button.
    Resuming,
    /// `AccountLoginBegin` sent; the challenge comes next.
    Begun,
    /// This PC's own hosted server accepted a fresh identity proof without the browser.
    LocalProof {
        receiver: std::sync::mpsc::Receiver<Zeroizing<String>>,
        nonce: String,
        since: Instant,
    },
    /// The account page is open in the browser.
    Browser(Controller),
    /// `AccountLoginFinish` sent.
    Finishing,
}

struct Attempt {
    url: String,
    /// The Friends service (its challenge must say so) or a community.
    people: bool,
    authority: Option<relay_protocol::handover::RoutePin>,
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
    static COMMUNITY: RefCell<Friends> = RefCell::new(Friends::default());
}

type Slot = &'static LocalKey<RefCell<Friends>>;

/// What the account panel shows about Friends.
pub(super) enum Status {
    Connected,
    Connecting,
    Failed(String),
    NotConnected,
}

pub(super) fn people_url() -> Option<String> {
    super::account::with_controller(|controller| controller.provider.as_ref().and_then(|provider| provider.people_url().ok()))
}

pub(super) fn connected_user<'a>(core: &'a Core, url: &str) -> Option<&'a str> {
    core.servers().iter().find(|server| {
        core.server_url(&server.server_id) == Some(url)
            && server.capabilities.iter().any(|c| c == "people-v1")
    }).map(|server| server.user.username.as_str())
}

fn connected(core: &Core, url: &str) -> bool {
    connected_user(core, url).is_some()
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
    let expected = saved_server_id(&url);
    begin(core, &FRIENDS, account, url, true, None, String::new(), expected, true, None)
}

/// Sign in to a community with the Relay account: `register` with an
/// invitation's code for a new member, otherwise a login to a saved one.
pub(super) fn account_login(
    core: &mut Core,
    url: String,
    register: bool,
    invite: String,
    expected: Option<String>,
    authority: Option<relay_protocol::handover::RoutePin>,
    initial_protection: Option<relay_protocol::ProtectionLevel>,
) -> Result<(), String> {
    let account = super::account::relay_account().ok_or("Sign in to your Relay account first.")?;
    cancel_slot(&COMMUNITY);
    begin(
        core,
        &COMMUNITY,
        account,
        url,
        false,
        authority,
        invite,
        expected,
        register,
        initial_protection,
    )
}

/// Where the community sign-in is: `Connecting` while it runs, `Failed`
/// with its reason, otherwise `NotConnected`.
pub(super) fn account_login_status() -> Status {
    COMMUNITY.with(|slot| {
        let slot = slot.borrow();
        match (&slot.attempt, &slot.error) {
            (Some(_), _) => Status::Connecting,
            (None, Some(error)) => Status::Failed(error.clone()),
            (None, None) => Status::NotConnected,
        }
    })
}

pub(super) fn cancel_account_login() {
    cancel_slot(&COMMUNITY);
    COMMUNITY.with(|slot| slot.borrow_mut().error = None);
}

#[allow(clippy::too_many_arguments)]
fn begin(
    core: &mut Core,
    slot: Slot,
    account: Account,
    url: String,
    people: bool,
    authority: Option<relay_protocol::handover::RoutePin>,
    invite: String,
    expected: Option<String>,
    register: bool,
    initial_protection: Option<relay_protocol::ProtectionLevel>,
) -> Result<(), String> {
    let request = core.request_id();
    let stay = media::prefs_get::<bool>("stay_signed_in").unwrap_or(true);
    let _ = core.send(Command::RememberNextLogins { enabled: stay });
    core.send(Command::AccountLoginBegin {
        authority: authority.clone(),
        url: url.clone(),
        expected_server_id: expected,
        invite: Zeroizing::new(invite),
        register,
        initial_protection,
        request_id: request,
    })
    .map_err(|_| "Relay is busy. Try again.".to_string())?;
    slot.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.error = None;
        slot.attempt = Some(Attempt {
            url,
            people,
            authority,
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
    cancel_slot(&FRIENDS);
}

fn cancel_slot(slot: Slot) {
    slot.with(|slot| {
        if let Some(attempt) = slot.borrow_mut().attempt.take() {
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
        cancel_slot(&COMMUNITY);
        return had;
    };
    let community = handoff(core, &COMMUNITY, &account);
    let Some(url) = people_url() else { return community };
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
                    people: true,
                    authority: None,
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
    // A saved login that does not reopen in time just offers the button.
    let slow = FRIENDS.with(|friends| {
        friends.borrow().attempt.as_ref().is_some_and(|a| matches!(a.step, Step::Resuming) && a.since.elapsed() > Duration::from_secs(30))
    });
    if slow {
        cancel();
        return true;
    }
    handoff(core, &FRIENDS, &account) || community
}

/// The browser hand-off and its proof, for one slot.
fn handoff(core: &mut Core, slot: Slot, account: &Account) -> bool {
    // A different Relay account ends an attempt made for the previous one.
    let stale = slot.with(|slot| {
        slot.borrow().attempt.as_ref().is_some_and(|a| a.account.issuer != account.issuer || a.account.subject != account.subject)
    });
    if stale {
        cancel_slot(slot);
        return true;
    }
    let ctx = core.repaint_context().clone();
    let service = super::account::with_controller(|controller| controller.provider.clone());
    let (open, finish, failed) = slot.with(|friends| {
        let mut friends = friends.borrow_mut();
        let Some(attempt) = friends.attempt.as_mut() else { return (None, None, None) };
        match &mut attempt.step {
            Step::LocalProof { receiver, nonce, since } => {
                let fallback_nonce = match receiver.try_recv() {
                    Ok(proof) if !proof.is_empty() => {
                        let command = Command::AccountLoginFinish {
                            authority: attempt.authority.clone(),
                            url: attempt.url.clone(),
                            expected_server_id: attempt.expected.clone().unwrap_or_default(),
                            challenge_id: attempt.challenge.take().unwrap_or_default(),
                            proof,
                            cancel: attempt.cancel.clone(),
                            request_id: attempt.request,
                            local_owner: true,
                        };
                        attempt.step = Step::Finishing;
                        return (None, Some(command), None);
                    }
                    Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(nonce.clone()),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        (since.elapsed() > Duration::from_secs(15)).then(|| nonce.clone())
                    }
                };
                if let Some(nonce) = fallback_nonce {
                    let Some(service) = service.clone() else {
                        return (None, None, Some("The Relay account service is unavailable.".into()));
                    };
                    let mut browser = Controller::default();
                    browser.provider = Some(service);
                    browser.start_community(ctx.clone(), nonce, attempt.account.clone());
                    let open = browser.poll();
                    attempt.step = Step::Browser(browser);
                    return (open, None, None);
                }
                (None, None, None)
            }
            Step::Browser(browser) => {
                let open = browser.poll();
                if let Some(error) = browser.error {
                    return (open, None, Some(error.to_owned()));
                }
                let finish = browser.take_link_proof().map(|proof| Command::AccountLoginFinish {
                    authority: attempt.authority.clone(),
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
            }
            _ => (None, None, None),
        }
    });
    if let Some(url) = open {
        core.open_in_browser(url.as_str());
    }
    if let Some(error) = failed {
        slot.with(|friends| {
            let mut friends = friends.borrow_mut();
            friends.attempt = None;
            friends.error = Some(error);
        });
        return true;
    }
    if let Some(command) = finish {
        if core.send(command).is_err() {
            slot.with(|friends| {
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
    let community = slot_update(core, &COMMUNITY, update);
    slot_update(core, &FRIENDS, update) || community
}

fn slot_update(core: &mut Core, slot: Slot, update: &Update) -> bool {
    let current = |request: u64, url: &str| {
        slot.with(|slot| slot.borrow().attempt.as_ref().is_some_and(|a| a.request == request && a.url == url))
    };
    match update {
        Update::AccountLoginChallenge { url, data, request_id, local_owner } if current(*request_id, url) => {
            let provider = serde_json::from_value::<relay_protocol::AccountProvider>(data["provider"].clone()).ok();
            let server = data["server_id"].as_str().filter(|s| uuid::Uuid::parse_str(s).is_ok()).map(str::to_owned);
            let nonce = data["nonce"].as_str().map(str::to_owned);
            let challenge = data["challenge_id"].as_str().filter(|s| uuid::Uuid::parse_str(s).is_ok()).map(str::to_owned);
            let service = super::account::with_controller(|controller| controller.provider.clone());
            let local_proof = (*local_owner)
                .then(|| super::account::with_controller(|controller| controller.request_server_proof()))
                .flatten();
            let ctx = core.repaint_context().clone();
            slot.with(|slot| {
                let mut slot = slot.borrow_mut();
                let Some(attempt) = slot.attempt.as_mut() else { return };
                let valid = match (&provider, &server, &nonce, &challenge, &service) {
                    (Some(provider), Some(server), Some(nonce), Some(_), Some(service)) => {
                        (!attempt.people || data["people_service"].as_bool() == Some(true))
                            && service.matches(provider)
                            && attempt.expected.as_ref().is_none_or(|e| e == server)
                            && challenge_matches(nonce, url, server)
                    }
                    _ => false,
                };
                if !valid {
                    let people = attempt.people;
                    slot.attempt = None;
                    slot.error = Some(if people {
                        "The Friends service identity changed. Check your connection and try again.".into()
                    } else {
                        "The account service or server identity changed. Check the invitation and try again.".into()
                    });
                    return;
                }
                attempt.expected = server;
                attempt.challenge = challenge;
                let nonce = nonce.unwrap_or_default();
                if let Some(receiver) = local_proof {
                    attempt.step = Step::LocalProof {
                        receiver,
                        nonce,
                        since: Instant::now(),
                    };
                    return;
                }
                let mut browser = Controller::default();
                browser.provider = service;
                browser.start_community(ctx, nonce, attempt.account.clone());
                attempt.step = Step::Browser(browser);
            });
            true
        }
        Update::AccountLoginComplete { url, request_id, bootstrap, .. } if current(*request_id, url) => {
            let wanted_people = slot.with(|slot| slot.borrow().attempt.as_ref().is_some_and(|a| a.people));
            let people = bootstrap.capabilities.iter().any(|c| c == "people-v1");
            slot.with(|slot| {
                let mut slot = slot.borrow_mut();
                slot.attempt = None;
                slot.error = (wanted_people && !people).then(|| "This address is not the Relay Friends service.".into());
            });
            if wanted_people && !people {
                let _ = core.send(Command::ForgetCommunity { url: url.clone() });
            }
            true
        }
        Update::Connected { url, .. } => {
            let mine = slot.with(|slot| slot.borrow().attempt.as_ref().is_some_and(|a| &a.url == url && matches!(a.step, Step::Resuming)));
            if mine {
                slot.with(|slot| slot.borrow_mut().attempt = None);
            }
            mine
        }
        Update::RequestFailed { request_id, error } => {
            let mine = slot.with(|slot| slot.borrow().attempt.as_ref().is_some_and(|a| a.request == *request_id));
            if mine {
                slot.with(|slot| {
                    let mut slot = slot.borrow_mut();
                    let resuming = slot.attempt.as_ref().is_some_and(|a| matches!(a.step, Step::Resuming));
                    slot.attempt = None;
                    // A saved login that no longer works just offers the button.
                    if !resuming {
                        slot.error = Some(error.clone());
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
