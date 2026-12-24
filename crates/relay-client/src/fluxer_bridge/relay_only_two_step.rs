//! "Two-step sign-in" in the Account panel: an authenticator app for the
//! password account of one community (`/api/authenticator` on its server).
//! A Relay account has its own, on the account service's page, so the section
//! is left out where a community takes only Relay accounts, and for guests.
//!
//! The server makes the secret and asks for the password at every step. The
//! typed password stays here, is never sent back to the page and is dropped
//! when the step is finished or the page is opened again.

use super::super::Core;
use crate::network::{AdminMethod, Command, Update};
use crate::relay_web::panel::{Action, Block, Field, Section, Variant};
use relay_fluxer_bridge::relay_host::ApiError;
use relay_protocol::Bootstrap;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const PASSWORD: &str = "two_step_password";
const CODE: &str = "two_step_code";
const PATH: &str = "/api/authenticator";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Job {
    Setup,
    Enable,
    Disable,
    Recovery,
}

impl Job {
    fn name(self) -> &'static str {
        match self {
            Self::Setup => "setup",
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Recovery => "recovery",
        }
    }
}

struct Setup {
    id: String,
    secret: Zeroizing<String>,
    uri: Zeroizing<String>,
    ends: Instant,
}

#[derive(Default)]
struct State {
    /// On or off, and how many recovery codes are left. None until it is read.
    status: Option<(bool, u64)>,
    loading: Option<u64>,
    /// The server could not say; without an answer there is nothing to offer.
    unreadable: bool,
    password: Zeroizing<String>,
    code: Zeroizing<String>,
    /// Part of the fields' ids: a finished step gives the page empty fields.
    round: u32,
    setup: Option<Setup>,
    busy: Option<(u64, Job)>,
    /// Shown once, until the person says they are saved.
    recovery: Vec<Zeroizing<String>>,
    error: Option<String>,
    notice: Option<&'static str>,
}

thread_local! {
    static STATES: RefCell<HashMap<String, State>> = RefCell::new(HashMap::new());
}

impl State {
    fn clear_typed(&mut self) {
        self.password = Zeroizing::default();
        self.code = Zeroizing::default();
        self.round = self.round.wrapping_add(1);
    }

    fn field(&self, id: &str, label: &str, placeholder: &str) -> Field {
        let id = format!("{id}_{}", self.round);
        if id.starts_with(PASSWORD) {
            return Field::password(&id, label, placeholder);
        }
        Field::Text { id, label: label.into(), value: self.code.to_string(), placeholder: Some(placeholder.into()), max: Some(64), error: None }
    }

    fn section(&self) -> Option<Section> {
        let (enabled, left) = self.status?;
        let mut section = Section::new(
            "relay-account-two-step",
            "Two-step sign-in",
            Some("Signing in with your password also asks for a code from an authenticator app, such as Google Authenticator, Aegis or 1Password."),
        );
        let idle = self.busy.is_none();
        if let Some(error) = &self.error {
            section.blocks.push(Block::Error { text: error.clone() });
        }
        if let Some(notice) = self.notice {
            section.blocks.push(Block::Success { text: notice.into() });
        }
        if !self.recovery.is_empty() {
            let codes = self.recovery.iter().map(|code| code.as_str()).collect::<Vec<_>>().join("\n");
            section.blocks.push(Block::Warning {
                title: "Save your recovery codes now".into(),
                text: "They are shown only once. Each code works one time instead of the app, for example if you lose your phone.".into(),
            });
            section.blocks.push(Block::Code { text: codes.clone(), copy: Some(codes) });
            section.actions.push(Action::new("two_step_saved", "I have saved them", Variant::Primary));
            return Some(section);
        }
        if let Some(setup) = &self.setup {
            section.blocks.push(Block::Text { text: "1. Scan this with your authenticator app, or type the key into it.".into() });
            section.blocks.push(Block::Qr { data: setup.uri.to_string(), label: "Code to scan with your authenticator app".into() });
            section.blocks.push(Block::Code { text: spaced(&setup.secret), copy: Some(setup.secret.to_string()) });
            section.blocks.push(Block::Text { text: "2. Type the six digits the app shows.".into() });
            section.blocks.push(Block::Note { text: "Your other PCs are signed out of this community when you turn it on. This PC stays signed in.".into() });
            section.fields.push(self.field(CODE, "Code from the app", "123456"));
            section.actions.push(Action::new("two_step_enable", "Turn on", Variant::Primary).enabled(idle));
            section.actions.push(Action::new("two_step_cancel", "Cancel", Variant::Secondary).enabled(idle));
            return Some(section);
        }
        let password = self.field(PASSWORD, "Your password for this community", "Password");
        if enabled {
            section.blocks.push(Block::Success { text: "Two-step sign-in is on.".into() });
            section.blocks.push(Block::Note { text: format!("Recovery codes left: {left}") });
            section.fields.push(password);
            section.fields.push(self.field(CODE, "Code from the app, or a recovery code", "123456"));
            section.blocks.push(Block::Note { text: "Both buttons sign your other PCs out of this community. This PC stays signed in.".into() });
            section.actions.push(Action::new("two_step_recovery", "Make new recovery codes", Variant::Secondary).enabled(idle));
            section.actions.push(Action::new("two_step_disable", "Turn off", Variant::Danger).enabled(idle));
        } else {
            section.fields.push(password);
            section.actions.push(Action::new("two_step_setup", "Set up", Variant::Primary).enabled(idle));
        }
        Some(section)
    }

    fn answered(&mut self, job: Job, data: &Value) {
        match job {
            Job::Setup => {
                let text = |key: &str| data[key].as_str().filter(|text| !text.is_empty()).map(|text| Zeroizing::new(text.to_owned()));
                let (Some(id), Some(secret), Some(uri)) = (data["setup_id"].as_str(), text("secret"), text("otpauth_uri")) else {
                    self.error = Some("The server's answer could not be read.".into());
                    return;
                };
                let ends = Instant::now() + Duration::from_secs(data["expires_in"].as_u64().unwrap_or(600).min(3600));
                self.setup = Some(Setup { id: id.to_owned(), secret, uri, ends });
            }
            Job::Enable | Job::Disable | Job::Recovery => {
                self.setup = None;
                self.clear_typed();
                self.recovery = data["recovery_codes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|code| code.as_str().map(|code| Zeroizing::new(code.to_owned())))
                    .collect();
                self.status = Some((job != Job::Disable, self.recovery.len() as u64));
                self.notice = Some(match job {
                    Job::Enable => "Two-step sign-in is on.",
                    Job::Disable => "Two-step sign-in is off.",
                    _ => "The old recovery codes no longer work.",
                });
            }
        }
    }
}

/// The key in groups of four, easier to type into a phone.
fn spaced(secret: &str) -> String {
    secret.as_bytes().chunks(4).map(String::from_utf8_lossy).collect::<Vec<_>>().join(" ")
}

fn friendly(error: &str) -> String {
    // How the server words a wrong password here. The person stays signed in.
    if error == "Sign in again" {
        "That password isn't right.".into()
    } else {
        super::account::friendly(error.to_owned())
    }
}

fn offered(bootstrap: &Bootstrap) -> bool {
    !bootstrap.account_login_only && bootstrap.user.role != relay_protocol::GUEST_ROLE
}

pub(super) fn section(bootstrap: &Bootstrap) -> Option<Section> {
    let key = super::account::scope(bootstrap);
    offered(bootstrap).then(|| STATES.with(|all| all.borrow().get(&key).and_then(State::section)))?
}

/// The panel was opened: ask the server, and forget what was typed before.
pub(super) fn opened(core: &mut Core, bootstrap: &Bootstrap, url: &str) {
    if !offered(bootstrap) {
        return;
    }
    let key = super::account::scope(bootstrap);
    let load = STATES.with(|all| {
        let mut all = all.borrow_mut();
        let state = all.entry(key.clone()).or_default();
        if state.busy.is_none() && state.setup.is_none() {
            state.clear_typed();
            state.error = None;
            state.notice = None;
        }
        state.loading.is_none() && state.busy.is_none() && !state.unreadable
    });
    if !load {
        return;
    }
    let request_id = core.request_id();
    if ask(core, bootstrap, url, request_id, AdminMethod::Get, Value::Null).is_ok() {
        STATES.with(|all| {
            if let Some(state) = all.borrow_mut().get_mut(&key) {
                state.loading = Some(request_id);
            }
        });
    }
}

fn ask(core: &mut Core, bootstrap: &Bootstrap, url: &str, request_id: u64, method: AdminMethod, body: Value) -> Result<(), ApiError> {
    let origin = super::origin_of(bootstrap, url);
    super::account::send(core, &bootstrap.server_id, Command::Admin { origin, method, path: PATH.into(), body, request_id })
}

/// True when the field belongs to this section.
pub(super) fn input(bootstrap: &Bootstrap, field: &str, value: &str) -> bool {
    let password = field.starts_with(PASSWORD);
    if !password && !field.starts_with(CODE) {
        return false;
    }
    STATES.with(|all| {
        let mut all = all.borrow_mut();
        let state = all.entry(super::account::scope(bootstrap)).or_default();
        // Something typed into a field of a step that is already over.
        if field.rsplit('_').next() != Some(state.round.to_string().as_str()) {
            return;
        }
        if password {
            state.password = Zeroizing::new(value.chars().take(256).collect());
        } else {
            state.code = Zeroizing::new(value.chars().take(64).collect());
        }
    });
    true
}

pub(super) fn action(core: &mut Core, bootstrap: &Bootstrap, url: &str, action: &str) -> Result<(), ApiError> {
    let key = super::account::scope(bootstrap);
    let request_id = core.request_id();
    let asked = STATES.with(|all| {
        let mut all = all.borrow_mut();
        let state = all.entry(key.clone()).or_default();
        if state.busy.is_some() {
            return Err(ApiError::field("action", "Wait for the current step."));
        }
        state.error = None;
        state.notice = None;
        let job = match action {
            "two_step_saved" => {
                state.recovery.clear();
                return Ok(None);
            }
            "two_step_cancel" => {
                state.setup = None;
                state.clear_typed();
                return Ok(None);
            }
            "two_step_setup" => Job::Setup,
            "two_step_enable" => Job::Enable,
            "two_step_disable" => Job::Disable,
            "two_step_recovery" => Job::Recovery,
            _ => return Err(ApiError::field("action", "Unknown button.")),
        };
        if job == Job::Enable && state.setup.as_ref().is_none_or(|setup| setup.ends <= Instant::now()) {
            state.setup = None;
            state.clear_typed();
            state.error = Some("The setup took too long. Start again.".into());
            return Ok(None);
        }
        if state.password.is_empty() {
            return Err(ApiError::field(PASSWORD, "Enter your password first."));
        }
        let code: String = state.code.chars().filter(|c| !c.is_whitespace()).collect();
        if job != Job::Setup && code.is_empty() {
            return Err(ApiError::field(CODE, "Enter the code from your authenticator app first."));
        }
        let mut body = json!({ "action": job.name(), "password": state.password.as_str() });
        if job != Job::Setup {
            body["code"] = json!(code);
        }
        if let Some(setup) = state.setup.as_ref().filter(|_| job == Job::Enable) {
            body["setup_id"] = json!(setup.id);
        }
        state.busy = Some((request_id, job));
        Ok(Some(body))
    })?;
    let Some(body) = asked else { return Ok(()) };
    ask(core, bootstrap, url, request_id, AdminMethod::Post, body).inspect_err(|_| {
        STATES.with(|all| {
            if let Some(state) = all.borrow_mut().get_mut(&key) {
                state.busy = None;
            }
        });
    })
}

/// True when the answer was for this section, so the panel is drawn again.
pub(super) fn on_update(update: &Update) -> bool {
    let (id, answer) = match update {
        Update::AdminResult { request_id, data } => (*request_id, Ok(data)),
        Update::RequestFailed { request_id, error } => (*request_id, Err(error)),
        _ => return false,
    };
    STATES.with(|all| {
        for state in all.borrow_mut().values_mut() {
            if state.loading == Some(id) {
                state.loading = None;
                match answer {
                    Ok(data) => {
                        state.status = data["enabled"].as_bool().map(|on| (on, data["recovery_codes_remaining"].as_u64().unwrap_or(0)));
                    }
                    // A server from before this existed: nothing is offered.
                    Err(_) => state.unreadable = state.status.is_none(),
                }
                return true;
            }
            if let Some((_, job)) = state.busy.filter(|(busy, _)| *busy == id) {
                state.busy = None;
                match answer {
                    Ok(data) => state.answered(job, data),
                    Err(error) => state.error = Some(friendly(error)),
                }
                return true;
            }
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buttons(state: &State) -> Vec<String> {
        state.section().unwrap().actions.iter().map(|a| a.id.clone()).collect()
    }

    #[test]
    fn it_is_turned_on_in_two_steps_and_the_codes_are_shown_until_saved() {
        let mut state = State::default();
        assert!(state.section().is_none(), "nothing is offered before the server answered");
        state.status = Some((false, 0));
        assert_eq!(buttons(&state), ["two_step_setup"]);

        state.password = Zeroizing::new("a password".into());
        let uri = "otpauth://totp/Relay?secret=ABCDEFGH";
        state.answered(Job::Setup, &json!({"setup_id": "s", "secret": "ABCDEFGH", "otpauth_uri": uri, "expires_in": 600}));
        assert_eq!(buttons(&state), ["two_step_enable", "two_step_cancel"]);
        let shown = serde_json::to_string(&state.section().unwrap()).unwrap();
        assert!(shown.contains("ABCD EFGH") && shown.contains(uri));
        assert!(!shown.contains("a password"), "the password never goes back to the page");

        state.answered(Job::Enable, &json!({"enabled": true, "recovery_codes": ["ONE", "TWO"]}));
        assert!(state.password.is_empty() && state.setup.is_none());
        assert_eq!(buttons(&state), ["two_step_saved"]);
        assert!(serde_json::to_string(&state.section().unwrap()).unwrap().contains("ONE\\nTWO"));
        state.recovery.clear();
        assert_eq!(buttons(&state), ["two_step_recovery", "two_step_disable"]);

        state.answered(Job::Disable, &json!({"enabled": false, "recovery_codes": []}));
        assert_eq!(buttons(&state), ["two_step_setup"]);
    }

    #[test]
    fn a_wrong_password_is_named_and_not_a_lost_sign_in() {
        assert_eq!(friendly("Sign in again"), "That password isn't right.");
        assert_eq!(friendly(relay_protocol::AUTHENTICATOR_INVALID), relay_protocol::AUTHENTICATOR_INVALID);
    }

    #[test]
    fn only_a_password_account_of_the_community_has_it() {
        let mut bootstrap = Bootstrap::default();
        assert!(offered(&bootstrap));
        bootstrap.user.role = relay_protocol::GUEST_ROLE.into();
        assert!(!offered(&bootstrap));
        bootstrap.user.role = "member".into();
        bootstrap.account_login_only = true;
        assert!(!offered(&bootstrap));
    }
}
