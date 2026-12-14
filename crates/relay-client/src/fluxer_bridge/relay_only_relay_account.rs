//! "Sign in or create a Relay account" on the sign-in screen
//! (`flow.open {kind: "relay_account"}`, row R54): the egui start page's
//! account path. Sign in to the Relay account in the browser (the same
//! Controller as the Account panel), choose one of the communities this PC
//! knows, and sign in to it with the account (`friends::account_login`).
//!
//! When it is done the dialog closes with `done: {login}` (`name@address`)
//! so the page signs in the usual way; the people area answers that login
//! from the session the core now holds, without a password.
//!
//! Friends and direct messages work without a saved community.

use super::super::super::{media, Core};
use super::super::{account, friends};
use crate::community::{normalize_url, SavedCommunity};
use crate::network::Update;
use crate::relay_web::panel::{self, Action, Block, Field, FlowView, Variant};
use relay_fluxer_bridge::relay_host::ApiError;
use serde_json::{json, Value};

pub(super) enum Step {
    /// Waiting for the Relay account (signed out, or the browser page open).
    Account,
    Friends { url: String },
    /// A community to sign in to.
    Choose,
    /// `account_login` runs for `url`.
    Signing { url: String },
}

pub(super) struct RelayAccount {
    pub(super) step: Step,
    chosen: String,
    error: Option<String>,
    /// What the account step last showed, so only a change redraws it.
    shown: String,
}

/// What a button asks of the dialog around it.
pub(super) enum Outcome {
    Done(Value),
    Stay,
    Close,
    /// Swap this dialog for the join dialog.
    Join,
    /// Swap this dialog for hosting a server on this PC.
    Host,
}

fn saved() -> Vec<SavedCommunity> {
    media::prefs_get::<Vec<SavedCommunity>>("communities").unwrap_or_default()
}

/// Communities a Relay-account login can open: not this PC's own server
/// before it has an owner, nor the Friends service.
fn choices() -> Vec<SavedCommunity> {
    let people = friends::people_url();
    saved().into_iter().filter(|c| Some(c.url.as_str()) != people.as_deref()
        && crate::community::account_destination(&c.url).is_ok()).collect()
}

fn signed_in() -> bool {
    account::relay_account().is_some()
}

pub(super) fn start() -> RelayAccount {
    // The sign-in button is next: have the service's details ready for it.
    account::with_controller(|controller| controller.warm_up());
    let chosen = media::prefs_get::<String>("server")
        .filter(|url| choices().iter().any(|c| &c.url == url))
        .or_else(|| choices().first().map(|c| c.url.clone()))
        .unwrap_or_default();
    RelayAccount { step: if signed_in() { Step::Choose } else { Step::Account }, chosen, error: None, shown: String::new() }
}

pub(super) fn input(flow: &mut RelayAccount, field: &str, value: &Value) -> Result<(), ApiError> {
    match (field, &flow.step) {
        ("community", Step::Choose) => {
            let url = value.as_str().ok_or_else(|| ApiError::field(field, "Expected text."))?;
            if !choices().iter().any(|c| c.url == url) {
                return Err(ApiError::field(field, "Choose one of the listed communities."));
            }
            flow.chosen = url.to_owned();
            Ok(())
        }
        _ => Err(ApiError::field("field", "This step has no such field.")),
    }
}

pub(super) fn action(core: &mut Core, flow: &mut RelayAccount, id: &str) -> Result<Outcome, ApiError> {
    flow.error = None;
    match (id, &flow.step) {
        ("register" | "sign_in", Step::Account) if account::with_controller(|c| c.provider.is_some()) => {
            let ctx = core.repaint_context().clone();
            let stay = media::prefs_get::<bool>("stay_signed_in").unwrap_or(true);
            account::with_controller(|controller| if id == "register" {
                controller.start_registration_remembered(ctx, stay)
            } else {
                controller.start_remembered(ctx, stay)
            });
        }
        ("friends", Step::Choose) => {
            let url = friends::people_url().ok_or_else(|| ApiError::field("action", "Friends is not configured."))?;
            friends::connect(core).map_err(|error| ApiError::field("action", error))?;
            if let Some(user) = friends::connected_user(core, &url) {
                return Ok(Outcome::Done(json!({"login": format!("{user}@{url}")})));
            }
            flow.step = Step::Friends { url };
        }
        ("cancel", Step::Friends { .. }) => {
            friends::cancel();
            flow.step = Step::Choose;
        }
        ("cancel_sign_in", Step::Account) => account::with_controller(crate::central_account::Controller::disconnect),
        ("continue", Step::Choose) => {
            let entry = choices().into_iter().find(|c| c.url == flow.chosen);
            let Some(entry) = entry else {
                return Err(ApiError::field("community", "Choose a community first."));
            };
            let url = crate::community::account_destination(&entry.url).map_err(|e| ApiError::field("community", e))?;
            let expected = (!entry.server_id.is_empty()).then(|| entry.server_id.clone());
            friends::account_login(core, url.clone(), false, String::new(), expected, None, None)
                .map_err(|error| ApiError::field("action", error))?;
            flow.step = Step::Signing { url };
        }
        ("cancel", Step::Signing { .. }) => {
            friends::cancel_account_login();
            flow.step = Step::Choose;
        }
        ("join", _) => return Ok(Outcome::Join),
        ("host", Step::Choose) => return Ok(Outcome::Host),
        ("close", _) => return Ok(Outcome::Close),
        _ => return Err(ApiError::field("action", "This button is not part of this step.")),
    }
    Ok(Outcome::Stay)
}

/// Every pass: the account sign-in in the browser, and a failed or
/// cancelled community sign-in. Returns whether the dialog changed.
pub(super) fn tick(core: &Core, flow: &mut RelayAccount) -> bool {
    match &flow.step {
        Step::Account if signed_in() => {
            flow.step = Step::Choose;
            true
        }
        Step::Friends { .. } => match friends::status(core) {
            friends::Status::Failed(error) => {
                flow.error = Some(error);
                flow.step = Step::Choose;
                true
            }
            friends::Status::NotConnected => {
                flow.step = Step::Choose;
                true
            }
            _ => false,
        },
        Step::Signing { .. } => match friends::account_login_status() {
            friends::Status::Failed(error) => {
                flow.error = Some(error);
                flow.step = Step::Choose;
                true
            }
            friends::Status::NotConnected => {
                flow.step = Step::Choose;
                true
            }
            _ => false,
        },
        // The account page's own progress (waiting, browser open, errors).
        Step::Account => {
            let now = account::with_controller(|c| format!("{}|{:?}", c.waiting() || c.resuming(), c.error));
            std::mem::replace(&mut flow.shown, now.clone()) != now
        }
        Step::Choose => false,
    }
}

/// The sign-in finished: remember it as egui does, and hand the page the
/// login to finish with. `Some(done)` closes the dialog.
pub(super) fn on_update(flow: &mut RelayAccount, update: &Update) -> Option<Value> {
    let wanted = match &flow.step {
        Step::Signing { url } | Step::Friends { url } => url,
        _ => return None,
    };
    let (url, bootstrap) = match update {
        Update::AccountLoginComplete { url, bootstrap, .. } | Update::Connected { url, bootstrap, .. } => (url, bootstrap),
        _ => return None,
    };
    if normalize_url(wanted).ok().as_deref() != Some(url.as_str()) && wanted != url {
        return None;
    }
    if matches!(flow.step, Step::Friends { .. }) {
        return (url == wanted && bootstrap.capabilities.iter().any(|c| c == "people-v1"))
            .then(|| json!({"login": format!("{}@{}", bootstrap.user.username, url)}));
    }
    let mut communities = saved();
    if let Some(entry) = communities.iter_mut().find(|c| &c.url == url) {
        entry.username = bootstrap.user.username.clone();
        entry.name = bootstrap.server_name.clone();
        entry.server_id = bootstrap.server_id.clone();
    }
    if let Err(error) = media::prefs_set("communities", &communities).and_then(|_| media::prefs_set("server", url)) {
        eprintln!("relay-web: could not remember the community: {error}");
    }
    Some(json!({ "login": format!("{}@{}", bootstrap.user.username, url) }))
}

pub(super) fn view(flow: &RelayAccount) -> FlowView {
    let mut view = FlowView { title: "Sign in or create a Relay account".into(), ..Default::default() };
    match &flow.step {
        Step::Account => {
            let (waiting, error, service) =
                account::with_controller(|c| (c.waiting() || c.resuming(), c.error, c.provider.is_some()));
            view.blocks.push(Block::Text {
                text: "Create a Relay account to use Friends and direct messages. No server or invitation needed.".into(),
            });
            if !service {
                view.blocks.push(Block::Warning {
                    title: "No Relay account service here".into(),
                    text: "This copy of Relay has no Relay account service set up. Sign in with your username, or join with an invitation.".into(),
                });
                view.actions.push(Action::new("join", "Join with an invitation", Variant::Primary));
            } else if waiting {
                view.blocks.push(Block::Status { text: "Confirm in your browser that it's you…".into(), busy: true });
                view.actions.push(Action::new("cancel_sign_in", "Cancel", Variant::Secondary));
            } else {
                view.actions.push(Action::new("join", "Join with an invitation instead", Variant::Secondary));
                view.actions.push(Action::new("register", "Create a Relay account", Variant::Secondary));
                view.actions.push(Action::new("sign_in", "Sign in with my browser", Variant::Primary));
            }
            if let Some(error) = error {
                view.blocks.push(Block::Error { text: error.into() });
            }
        }
        Step::Choose => {
            let handle = account::relay_account().map(|a| a.handle).unwrap_or_default();
            view.blocks.push(Block::Success { text: format!("Signed in as @{handle}.") });
            let options: Vec<panel::Choice> = choices()
                .into_iter()
                .map(|c| panel::Choice {
                    label: if c.name.is_empty() { c.url.clone() } else { c.name.clone() },
                    description: Some(c.url.clone()),
                    value: c.url,
                    disabled: false,
                })
                .collect();
            if options.is_empty() {
                view.blocks.push(Block::Text {
                    text: "You can use Friends and direct messages now. Joining or hosting a community is optional.".into(),
                });
                view.actions.push(Action::new("host", "Host a server on this PC", Variant::Secondary));
                view.actions.push(Action::new("join", "Invitation or server address", Variant::Primary));
            } else {
                view.fields.push(Field::Choice {
                    id: "community".into(),
                    label: "Open a community".into(),
                    value: flow.chosen.clone(),
                    options,
                    error: None,
                });
                view.actions.push(Action::new("join", "Join another with an invitation", Variant::Secondary));
                view.actions.push(Action::new("continue", "Continue", Variant::Primary).enabled(!flow.chosen.is_empty()));
            }
            view.actions.push(Action::new("friends", "Open Friends and DMs", Variant::Primary));
        }
        Step::Signing { .. } | Step::Friends { .. } => {
            view.blocks.push(Block::Status { text: "Confirm in your browser that it's you…".into(), busy: true });
            view.blocks.push(Block::Note { text: "Relay opened your Relay account's page. Come back here when it says you're done.".into() });
            view.actions.push(Action::new("cancel", "Cancel", Variant::Secondary));
        }
    }
    if let Some(error) = &flow.error {
        view.blocks.push(Block::Error { text: error.clone() });
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friends_can_open_without_joining_or_hosting() {
        let flow = RelayAccount { step: Step::Choose, chosen: String::new(), error: None, shown: String::new() };
        let ids: Vec<_> = view(&flow).actions.into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["host", "join", "friends"]);
    }

    #[test]
    fn signing_shows_only_cancel() {
        let flow = RelayAccount { step: Step::Signing { url: "https://relay.example".into() }, chosen: String::new(), error: None, shown: String::new() };
        let ids: Vec<_> = view(&flow).actions.into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["cancel"]);
    }

    #[test]
    fn only_the_dialogs_own_address_finishes_it() {
        let mut flow = RelayAccount { step: Step::Signing { url: "https://relay.example".into() }, chosen: String::new(), error: None, shown: String::new() };
        assert!(on_update(&mut flow, &Update::Busy(false)).is_none());
    }
}
