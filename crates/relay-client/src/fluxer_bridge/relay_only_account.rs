//! The Account panel (`panel: "account"`, rows R54, R56 and R58), shown at
//! the end of Fluxer's "My Account" security tab:
//!
//! - Relay account: the shared account service (`central_account.rs`), with
//!   the same Controller the classic window uses. Sign in opens the person's
//!   browser; "Stay signed in on this PC" and sign out behave as in
//!   `central_account_ui.rs`, including forgetting saved community logins
//!   when a different Relay account signs in.
//! - Two-step sign-in for the selected community (`relay_only_two_step.rs`).
//! - Community password recovery code for the selected community.
//! - Download my data from the selected community (Relay opens the save
//!   dialog and writes the ZIP; the page never names a path).
//!
//! Fluxer's own security screens (password, sessions) are
//! wired to Relay's routes by the people area and are not repeated here.

use super::super::{media, Core};
use crate::central_account::{Account, Controller};
use crate::network::{AdminMethod, Command, PasskeyAction, Update};
use crate::relay_web::panel::{Action, Block, Field, PanelView, Row, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::Bootstrap;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;

pub(super) const PANEL: &str = "account";

#[derive(Default)]
struct RelayAccount {
    controller: Option<Controller>,
    resumed: bool,
    /// `ForgetAccountSessions` on its way, after a sign out or an account change.
    cleaning: Option<u64>,
    cleanup_error: Option<String>,
    /// What the page last saw, so a change pushes a new view.
    shown: String,
}

enum Save {
    Choosing(mpsc::Receiver<Option<PathBuf>>),
    Writing(String),
}

enum PasskeyJob {
    Register(String),
    Remove,
    Confirm(String),
}

/// Per community and account: passkeys, the recovery code just issued and the export.
#[derive(Default)]
struct Community {
    pending_code: Option<u64>,
    /// Shown once on this page and never saved.
    code: Option<String>,
    export: Option<Save>,
    error: Option<String>,
    notice: Option<String>,
    passkeys: Option<Vec<Value>>,
    passkeys_loading: Option<u64>,
    passkey_name: String,
    passkey_busy: Option<(u64, PasskeyJob)>,
    /// Name waiting for Windows Hello confirmation before registering.
    passkey_confirm_name: Option<String>,
    passkey_error: Option<String>,
    passkey_notice: Option<String>,
}

thread_local! {
    static ACCOUNT: RefCell<RelayAccount> = RefCell::new(RelayAccount::default());
    static COMMUNITIES: RefCell<HashMap<String, Community>> = RefCell::new(HashMap::new());
    static GUILD: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn stay_signed_in() -> bool {
    media::prefs_get::<bool>("stay_signed_in").unwrap_or(true)
}

pub(super) fn with_controller<R>(run: impl FnOnce(&mut Controller) -> R) -> R {
    ACCOUNT.with(|account| {
        run(account.borrow_mut().controller.get_or_insert_with(|| {
            let controller = Controller::default();
            // A sign-in soon after start then opens the browser at once.
            controller.warm_up();
            controller
        }))
    })
}

/// The signed-in Relay account, for other parts of the new window.
pub(crate) fn relay_account() -> Option<Account> {
    with_controller(|controller| controller.account.clone())
}

pub(super) fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

pub(super) fn friendly(error: String) -> String {
    if error == relay_protocol::CONFIRMATION_REQUIRED {
        "Relay must confirm it's you first. Sign in to this community again, then try once more within ten minutes.".into()
    } else {
        error
    }
}

/// Every community login that goes with the Relay account's choices. A guest
/// place is not one of them: it has no password and belongs to no account, so
/// a removed login there would lose the place for good.
fn session_urls(core: &Core) -> Vec<String> {
    let saved: Vec<crate::community::SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    let mut guests: Vec<String> = saved.iter().filter(|saved| saved.guest).map(|saved| saved.url.clone()).collect();
    guests.extend(core.servers().iter().filter_map(|server| {
        let url = core.server_url(&server.server_id)?;
        super::flows::keep_place::is_guest(server, url).then(|| url.to_owned())
    }));
    let people = with_controller(|controller| controller.provider.as_ref().and_then(|provider| provider.people_url().ok()));
    let mut urls: Vec<String> = saved.into_iter().map(|saved| saved.url).chain(core.urls.values().cloned()).chain(people).filter(|url| !guests.contains(url)).collect();
    urls.sort();
    urls.dedup();
    urls
}

fn sign_out_action(enabled: bool) -> Action {
    Action::new("sign_out", "Sign out of Relay", Variant::Secondary)
        .enabled(enabled)
        .confirm("Sign out of Relay?", "Relay forgets your Relay account and the saved logins of its servers on this PC.", "Sign out", None)
}

fn account_section(state: &RelayAccount, friends: super::friends::Status) -> Option<Section> {
    let controller = state.controller.as_ref()?;
    let Some(provider) = controller.provider.as_ref() else {
        let error = controller.error?;
        let mut section = Section::new("relay-account", "Relay account", Some("Optional shared account"));
        section.blocks.push(Block::Error { text: error.into() });
        return Some(section);
    };
    let mut section = Section::new("relay-account", "Relay account", Some("Your unique Relay name at the shared account service."));
    section.blocks.push(Block::Note { text: format!("Account service: {}", provider.service()) });
    section.fields.push(crate::relay_web::panel::Field::check(
        "stay_signed_in",
        "Stay signed in on this PC",
        "Remember your Relay account and connected servers in Windows' protected credential storage. Sign out to remove saved logins.",
        stay_signed_in(),
    ));
    // Friends has a login of its own, which outlives the account's.
    let friends_open = matches!(friends, super::friends::Status::Connected);
    if let Some(account) = &controller.account {
        let handle = format!("@{}", account.handle);
        section.blocks.push(Block::Code { text: handle.clone(), copy: Some(handle) });
        section.blocks.push(Block::Link { text: "Manage password, authenticator and recovery".into(), url: provider.management_url() });
        section.actions.push(sign_out_action(state.cleaning.is_none()));
        if controller.short_lived_login() {
            section.actions.push(Action::new("renew", "Renew saved login", Variant::Secondary));
        }
        use super::friends::Status;
        match friends {
            Status::Connected => section.blocks.push(Block::Success { text: "Friends is connected.".into() }),
            Status::Connecting => {
                section.blocks.push(Block::Status { text: "Connecting to Friends… If your browser opened, confirm there.".into(), busy: true });
                section.actions.push(Action::new("cancel_friends", "Cancel", Variant::Secondary));
            }
            Status::Failed(error) => {
                section.blocks.push(Block::Error { text: error });
                section.actions.push(Action::new("connect_friends", "Connect to Friends", Variant::Primary));
            }
            Status::NotConnected => {
                section.blocks.push(Block::Note { text: "Friends: messages and calls with your Relay friends, across servers.".into() });
                section.actions.push(Action::new("connect_friends", "Connect to Friends", Variant::Primary));
            }
        }
    } else if controller.waiting() {
        let text = if controller.browser_ready() {
            "Continue in your browser. Relay will show your account here when sign-in finishes."
        } else if controller.resuming() {
            "Restoring your saved login…"
        } else {
            "Contacting the Relay account service…"
        };
        section.blocks.push(Block::Status { text: text.into(), busy: true });
        section.actions.push(Action::new("cancel_sign_in", "Cancel sign-in", Variant::Secondary));
    } else {
        if friends_open {
            section.actions.push(sign_out_action(state.cleaning.is_none()));
        } else {
            section.actions.push(Action::new("register", "Create a Relay account", Variant::Secondary).enabled(state.cleaning.is_none()));
        }
        let label = if friends_open { "Confirm your Relay account" } else { "Sign in to Relay account" };
        section.actions.push(Action::new("sign_in", label, Variant::Primary).enabled(state.cleaning.is_none()));
    }
    if state.cleaning.is_some() {
        section.blocks.push(Block::Status { text: "Removing the previous account's saved logins…".into(), busy: true });
    }
    let ended = friends_open && controller.error == Some(crate::central_account::SESSION_ENDED);
    if ended {
        section.blocks.push(Block::Note {
            text: "You are still signed in to Friends and your servers. Relay asks you to confirm your Relay account in the browser only when you join another server with it.".into(),
        });
    }
    for problem in [controller.error.filter(|_| !ended).map(str::to_owned), state.cleanup_error.clone()].into_iter().flatten() {
        section.blocks.push(Block::Error { text: problem });
    }
    if let Some(warning) = controller.warning {
        section.blocks.push(Block::Note { text: warning.into() });
    }
    section.blocks.push(Block::Note {
        text: "Use this account to join participating servers. Existing server accounts can be linked explicitly; their messages and private chat keys stay with them.".into(),
    });
    Some(section)
}

fn community_sections(bootstrap: &Bootstrap, state: &Community) -> Vec<Section> {
    let mut sections = Vec::new();
    let mut passkeys = Section::new(
        "relay-account-passkeys",
        "Passkeys",
        Some("Sign in and confirm it's you with Windows Hello (PIN, face or fingerprint) instead of your password."),
    );
    if let Some(error) = &state.passkey_error {
        passkeys.blocks.push(Block::Error { text: error.clone() });
    }
    if let Some(notice) = &state.passkey_notice {
        passkeys.blocks.push(Block::Success { text: notice.clone() });
    }
    let list = state.passkeys.as_deref().unwrap_or(&[]);
    if state.passkeys_loading.is_some() && state.passkeys.is_none() {
        passkeys.blocks.push(Block::Status {
            text: "Loading passkeys…".into(),
            busy: true,
        });
    }
    let pk_busy = state.passkey_busy.is_some();
    for item in list {
        let Some(id) = item["id"].as_str() else {
            continue;
        };
        let title = item["name"].as_str().unwrap_or("Passkey").to_owned();
        let meta = match (item["created_at"].as_str(), item["last_used_at"].as_str()) {
            (Some(created), Some(used)) => Some(format!("Added {created} · last used {used}")),
            (Some(created), None) => Some(format!("Added {created}")),
            _ => None,
        };
        passkeys.rows.push(Row {
            id: id.to_owned(),
            title,
            meta,
            badge: None,
            actions: vec![Action::new("remove_passkey", "Remove", Variant::Danger)
                .enabled(!pk_busy)
                .confirm(
                    "Remove passkey?",
                    "You will no longer be able to sign in with this passkey.",
                    "Remove",
                    None,
                )],
        });
    }
    if !crate::passkeys::available() {
        passkeys.blocks.push(Block::Note {
            text: "Windows Hello isn't available on this PC.".into(),
        });
    } else {
        if let Some((_, PasskeyJob::Register(_) | PasskeyJob::Confirm(_))) = &state.passkey_busy {
            passkeys.blocks.push(Block::Status {
                text: "Waiting for Windows Hello…".into(),
                busy: true,
            });
        }
        passkeys.fields.push(Field::Text {
            id: "passkey_name".into(),
            label: "Passkey name".into(),
            value: state.passkey_name.clone(),
            placeholder: Some("Name, like \"Desk PC\"".into()),
            max: Some(64),
            error: None,
        });
        if state.passkey_confirm_name.is_some() && !list.is_empty() {
            passkeys.actions.push(
                Action::new("confirm_passkey", "Confirm with Windows Hello", Variant::Primary)
                    .enabled(!pk_busy),
            );
        }
        passkeys.actions.push(
            Action::new("add_passkey", "Add a passkey", Variant::Secondary)
                .enabled(!pk_busy && !state.passkey_name.trim().is_empty() && list.len() < 10),
        );
    }
    sections.push(passkeys);

    let mut data = Section::new(
        "relay-account-data",
        "Download my data",
        Some("A ZIP of what this community's server keeps about you: your profile, messages, files, friends and reports."),
    );
    data.blocks.push(Block::Note {
        text: "The server can't read protected messages, so Relay adds the readable copies stored on this PC. You'll be asked to confirm it's you.".into(),
    });
    if let Some(error) = &state.error {
        data.blocks.push(Block::Error { text: error.clone() });
    }
    if let Some(notice) = &state.notice {
        data.blocks.push(Block::Success { text: notice.clone() });
    }
    if matches!(state.export, Some(Save::Writing(_))) {
        data.blocks.push(Block::Status { text: "Saving your data to this PC…".into(), busy: true });
    }
    data.actions.push(Action::new("download_data", "Download my data", Variant::Secondary).enabled(state.export.is_none()));
    sections.push(data);
    if !bootstrap.account_login_only {
        let mut code = Section::new(
            "relay-account-recovery",
            "Community password recovery code",
            Some("Save a recovery code somewhere safe. If this community moves to a new host, community passwords do not move with it; the code lets you set a new one."),
        );
        code.advanced = true;
        if let Some(issued) = &state.code {
            code.blocks.push(Block::Code { text: issued.clone(), copy: Some(issued.clone()) });
            code.blocks.push(Block::Warning { title: "Write this down now".into(), text: "It is shown only once.".into() });
        }
        code.actions.push(
            Action::new("recovery_code", "Create recovery code", Variant::Secondary)
                .enabled(state.pending_code.is_none())
                .confirm("Create a new recovery code?", "Creating a new code replaces the old one.", "Create", None),
        );
        sections.push(code);
    }
    sections
}

fn view(core: &Core, bootstrap: Option<&Bootstrap>) -> PanelView {
    let friends = super::friends::status(core);
    let mut sections: Vec<Section> = ACCOUNT.with(|account| account_section(&account.borrow(), friends)).into_iter().collect();
    if let Some(bootstrap) = bootstrap {
        let key = scope(bootstrap);
        // Each community has its own password, so say which one this is.
        if !bootstrap.capabilities.iter().any(|c| c == "people-v1") {
            sections.push(Section::new(
                "relay-account-community",
                &format!("Your account in {}", bootstrap.server_name),
                Some("The password, two-step sign-in, passkeys and data on this page belong to this community. For another one, open it first, or choose \u{201c}Show its settings\u{201d} under Network."),
            ));
        }
        sections.extend(super::two_step::section(bootstrap));
        let community = COMMUNITIES.with(|all| all.borrow().get(&key).map(|state| community_sections(bootstrap, state)));
        sections.extend(community.unwrap_or_else(|| community_sections(bootstrap, &Community::default())));
    }
    PanelView { sections, ..Default::default() }
}

fn selected_bootstrap(core: &Core, community: Option<&str>) -> Option<(Bootstrap, String)> {
    super::selected(core, community).map(|(bootstrap, url)| (bootstrap.clone(), url.to_owned()))
}

fn ensure_resumed(core: &Core) {
    let ctx = core.repaint_context().clone();
    ACCOUNT.with(|account| {
        let mut account = account.borrow_mut();
        if account.resumed {
            return;
        }
        account.resumed = true;
        let controller = account.controller.get_or_insert_with(Controller::default);
        controller.resume(ctx, stay_signed_in());
    });
}

pub(super) fn get(core: &mut Core, community: Option<&str>, guild_id: Option<&str>) -> Result<PanelView, ApiError> {
    ensure_resumed(core);
    GUILD.with(|guild| *guild.borrow_mut() = guild_id.map(str::to_owned));
    let chosen = selected_bootstrap(core, community);
    if let Some((bootstrap, url)) = &chosen {
        super::two_step::opened(core, bootstrap, url);
        let key = scope(bootstrap);
        let should_load = COMMUNITIES.with(|all| {
            let all = all.borrow();
            all.get(&key).is_none_or(|state| state.passkeys.is_none() && state.passkeys_loading.is_none())
        });
        if should_load {
            let request_id = core.request_id();
            let origin = super::origin_of(bootstrap, url);
            if send(
                core,
                &bootstrap.server_id,
                Command::Admin {
                    origin,
                    method: AdminMethod::Get,
                    path: "/api/passkeys".into(),
                    body: Value::Null,
                    request_id,
                },
            )
            .is_ok()
            {
                COMMUNITIES.with(|all| {
                    all.borrow_mut().entry(key).or_default().passkeys_loading = Some(request_id);
                });
            }
        }
    }
    Ok(view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap)))
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default();
    let chosen = selected_bootstrap(core, community);
    if field == "passkey_name" {
        let name = params
            .get("value")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::field(field, "Expected text."))?;
        let (bootstrap, _) = chosen
            .as_ref()
            .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
        let key = scope(bootstrap);
        COMMUNITIES.with(|all| {
            let mut all = all.borrow_mut();
            let state = all.entry(key).or_default();
            state.passkey_name = name.chars().take(64).collect();
            state.passkey_error = None;
        });
        return Ok(view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap)));
    }
    if let (Some((bootstrap, _)), Some(value)) = (&chosen, params.get("value").and_then(Value::as_str)) {
        if super::two_step::input(bootstrap, field, value) {
            return Ok(view(core, Some(bootstrap)));
        }
    }
    let Some(on) = params.get("value").and_then(Value::as_bool).filter(|_| field == "stay_signed_in") else {
        return Err(ApiError::field("field", "Unknown setting."));
    };
    media::prefs_set("stay_signed_in", &on).map_err(|error| ApiError::field("stay_signed_in", error))?;
    with_controller(|controller| {
        if let Err(warning) = controller.set_remember(on) {
            controller.warning = Some(warning);
        }
    });
    let urls = session_urls(core);
    let _ = core.send(Command::RememberAccountSessions { enabled: on, urls });
    Ok(view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap)))
}

/// The saved logins belong to another Relay account than the one signed in
/// now. A first Relay account on this PC is no other account: the servers the
/// person already uses stay signed in.
fn other_account(changed: bool, previous: Option<&(String, String)>, current: Option<&(String, String)>) -> bool {
    current.is_some_and(|current| changed || previous.is_some_and(|previous| previous != current))
}

#[test]
fn a_first_relay_account_keeps_the_logins_already_on_this_pc() {
    let id = |subject: &str| ("https://accounts.example".to_owned(), subject.to_owned());
    let (a, b) = (id("a"), id("b"));
    assert!(!other_account(false, None, Some(&a)));
    assert!(!other_account(false, Some(&a), Some(&a)));
    assert!(other_account(false, Some(&a), Some(&b)));
    assert!(other_account(true, None, Some(&b)));
    assert!(!other_account(true, Some(&a), None));
}

fn forget_sessions(core: &mut Core) {
    let urls = session_urls(core);
    for url in &urls {
        core.unkeep(url);
    }
    let request_id = core.request_id();
    let sent = core.send(Command::ForgetAccountSessions { urls, request_id });
    ACCOUNT.with(|account| {
        let mut account = account.borrow_mut();
        match sent {
            Ok(()) => {
                account.cleaning = Some(request_id);
                account.cleanup_error = None;
            }
            Err(_) => account.cleanup_error = Some("Relay could not remove the previous account's saved logins. Try again.".into()),
        }
    });
}

pub(super) fn action(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    ensure_resumed(core);
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    let ctx = core.repaint_context().clone();
    let chosen = selected_bootstrap(core, community);
    match action.as_str() {
        "register" => with_controller(|controller| controller.start_registration_remembered(ctx, stay_signed_in())),
        "sign_in" | "renew" => with_controller(|controller| controller.start_remembered(ctx, stay_signed_in())),
        "cancel_sign_in" => with_controller(Controller::disconnect),
        "connect_friends" => super::friends::connect(core).map_err(|error| ApiError::field("action", error))?,
        "cancel_friends" => super::friends::cancel(),
        "sign_out" => {
            super::friends::cancel();
            forget_sessions(core);
            let forgot = with_controller(Controller::forget);
            if let Err(error) = forgot {
                with_controller(|controller| controller.error = Some(error));
            }
        }
        "recovery_code" | "download_data" | "add_passkey" | "remove_passkey" | "confirm_passkey" => {
            let (bootstrap, url) = chosen.clone().ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
            let row = params.get("row").and_then(Value::as_str).map(str::to_owned);
            let key = scope(&bootstrap);
            let mut state = COMMUNITIES.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
            let result = community_action(core, &bootstrap, &url, &mut state, &action, row.as_deref());
            COMMUNITIES.with(|all| all.borrow_mut().insert(key, state));
            result?;
        }
        step if step.starts_with("two_step_") => {
            let (bootstrap, url) = chosen.as_ref().ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
            super::two_step::action(core, bootstrap, url, step)?;
        }
        _ => return Err(ApiError::field("action", "Unknown button.")),
    }
    Ok(view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap)))
}

fn community_action(
    core: &mut Core,
    bootstrap: &Bootstrap,
    url: &str,
    state: &mut Community,
    action: &str,
    row: Option<&str>,
) -> Result<(), ApiError> {
    match action {
        "add_passkey" => {
            state.passkey_error = None;
            state.passkey_notice = None;
            if state.passkey_busy.is_some() {
                return Err(ApiError::field("action", "Wait for the current step."));
            }
            let name = state.passkey_name.trim().to_owned();
            if name.is_empty() {
                return Err(ApiError::field("passkey_name", "Enter a name for this passkey first."));
            }
            let request_id = core.request_id();
            let origin = super::origin_of(bootstrap, url);
            send(
                core,
                &bootstrap.server_id,
                Command::Passkey {
                    origin,
                    action: PasskeyAction::Register { name: name.clone() },
                    request_id,
                },
            )?;
            state.passkey_busy = Some((request_id, PasskeyJob::Register(name)));
            state.passkey_confirm_name = None;
            return Ok(());
        }
        "confirm_passkey" => {
            state.passkey_error = None;
            state.passkey_notice = None;
            if state.passkey_busy.is_some() {
                return Err(ApiError::field("action", "Wait for the current step."));
            }
            let Some(name) = state.passkey_confirm_name.clone() else {
                return Err(ApiError::field("action", "No passkey is waiting for confirmation."));
            };
            let request_id = core.request_id();
            let origin = super::origin_of(bootstrap, url);
            send(
                core,
                &bootstrap.server_id,
                Command::Passkey {
                    origin,
                    action: PasskeyAction::Confirm,
                    request_id,
                },
            )?;
            state.passkey_busy = Some((request_id, PasskeyJob::Confirm(name)));
            return Ok(());
        }
        "remove_passkey" => {
            state.passkey_error = None;
            state.passkey_notice = None;
            if state.passkey_busy.is_some() {
                return Err(ApiError::field("action", "Wait for the current step."));
            }
            let id = row
                .filter(|id| !id.is_empty() && !id.contains('/'))
                .ok_or_else(|| ApiError::field("row", "Choose a passkey from the list."))?;
            let request_id = core.request_id();
            let origin = super::origin_of(bootstrap, url);
            send(
                core,
                &bootstrap.server_id,
                Command::Admin {
                    origin,
                    method: AdminMethod::Delete,
                    path: format!("/api/passkeys/{id}"),
                    body: Value::Null,
                    request_id,
                },
            )?;
            state.passkey_busy = Some((request_id, PasskeyJob::Remove));
            return Ok(());
        }
        _ => {}
    }
    state.error = None;
    state.notice = None;
    match action {
        "recovery_code" => {
            if state.pending_code.is_some() {
                return Err(ApiError::field("action", "Wait for the current step."));
            }
            state.code = None;
            let request_id = core.request_id();
            let origin = super::origin_of(bootstrap, url);
            let command = Command::Admin { origin, method: AdminMethod::Post, path: "/api/password/recovery-code".into(), body: Value::Null, request_id };
            send(core, &bootstrap.server_id, command)?;
            state.pending_code = Some(request_id);
        }
        _ => {
            if state.export.is_some() {
                return Err(ApiError::field("action", "Wait for the current step."));
            }
            let name = bootstrap.user.username.clone();
            let wake = core.repaint_context().clone();
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let path = rfd::FileDialog::new().set_file_name(format!("relay-data-{name}.zip")).add_filter("ZIP archive", &["zip"]).save_file();
                let _ = sender.send(path);
                wake.request_repaint();
            });
            state.export = Some(Save::Choosing(receiver));
        }
    }
    Ok(())
}

pub(super) fn send(core: &mut Core, server_id: &str, command: Command) -> Result<(), ApiError> {
    core.on_server(server_id, command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })
}

fn push(core: &mut Core) {
    let guild = GUILD.with(|guild| guild.borrow().clone());
    let community = guild.as_deref().and_then(|id| id.parse::<u64>().ok()).and_then(|id| match core.ids().relay_id(id)? {
        (relay_fluxer_bridge::ids::Kind::Community, id) => Some(id.to_owned()),
        _ => None,
    });
    let chosen = selected_bootstrap(core, community.as_deref());
    let view = view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap));
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, guild.as_deref(), &view)).to_json());
}

/// Browser hand-off, account changes and the save dialog's answer.
pub(super) fn tick(core: &mut Core) {
    let mut changed = false;
    // A saved login is restored at start, as in the classic window.
    ensure_resumed(core);
    {
        let (url, needs_cleanup, signature) = with_controller(|controller| {
            let url = controller.poll();
            let previous: Option<(String, String)> = media::prefs_get("last_relay_identity").unwrap_or_default();
            let account_changed = controller.take_account_change();
            let current = controller.account.as_ref().map(|account| (account.issuer.clone(), account.subject.clone()));
            let needs_cleanup = other_account(account_changed, previous.as_ref(), current.as_ref());
            if previous.is_none() && current.is_some() && !needs_cleanup {
                let _ = media::prefs_set("last_relay_identity", &current);
            }
            let signature = format!(
                "{:?}|{}|{}|{}|{:?}|{:?}",
                controller.account.as_ref().map(|account| &account.handle),
                controller.waiting(),
                controller.browser_ready(),
                controller.resuming(),
                controller.error,
                controller.warning
            );
            (url, needs_cleanup, signature)
        });
        if let Some(url) = url {
            core.open_in_browser(url.as_str());
        }
        let cleaning = ACCOUNT.with(|account| account.borrow().cleaning.is_some());
        if needs_cleanup && !cleaning {
            forget_sessions(core);
        }
        changed |= ACCOUNT.with(|account| {
            let mut account = account.borrow_mut();
            std::mem::replace(&mut account.shown, signature.clone()) != signature
        });
    }
    changed |= super::friends::tick(core);
    let picked = COMMUNITIES.with(|all| {
        all.borrow_mut().iter_mut().find_map(|(key, state)| {
            let Some(Save::Choosing(receiver)) = &state.export else { return None };
            match receiver.try_recv() {
                Ok(path) => Some((key.clone(), path)),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some((key.clone(), None)),
            }
        })
    });
    if let Some((key, path)) = picked {
        let server_id = key.split('|').next().unwrap_or_default().to_owned();
        let result = match path {
            None => Ok(None),
            Some(path) => {
                let operation_id = crate::network::operation_id();
                send(core, &server_id, Command::ExportAccount { path, operation_id: operation_id.clone() }).map(|()| Some(operation_id))
            }
        };
        COMMUNITIES.with(|all| {
            if let Some(state) = all.borrow_mut().get_mut(&key) {
                state.export = None;
                match result {
                    Ok(Some(operation_id)) => state.export = Some(Save::Writing(operation_id)),
                    Ok(None) => {}
                    Err(error) => state.error = Some(error.message.clone()),
                }
            }
        });
        changed = true;
    }
    if changed {
        push(core);
    }
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let friends = super::friends::on_update(core, update);
    let handled = friends || super::two_step::on_update(update) || match update {
        Update::AccountSessionsForgotten { request_id, result } => ACCOUNT.with(|account| {
            let mut account = account.borrow_mut();
            if account.cleaning != Some(*request_id) {
                return false;
            }
            account.cleaning = None;
            match result {
                Ok(()) => {
                    account.cleanup_error = None;
                    let identity = account.controller.as_ref().and_then(|c| c.account.as_ref()).map(|a| (a.issuer.clone(), a.subject.clone()));
                    let _ = media::prefs_set("last_relay_identity", &identity);
                }
                Err(_) => {
                    account.cleanup_error = Some("Windows could not remove the previous account's saved logins. Try again before opening this account.".into());
                }
            }
            true
        }),
        Update::AdminResult { request_id, .. } | Update::RequestFailed { request_id, .. } => {
            let mut followup: Option<(String, Option<String>)> = None;
            let matched = COMMUNITIES.with(|all| {
                let mut all = all.borrow_mut();
                if let Some((key, state)) = all.iter_mut().find(|(_, s)| s.passkeys_loading == Some(*request_id)) {
                    state.passkeys_loading = None;
                    match update {
                        Update::AdminResult { data, .. } => {
                            state.passkeys = Some(
                                data.get("passkeys")
                                    .and_then(Value::as_array)
                                    .cloned()
                                    .unwrap_or_default(),
                            );
                        }
                        Update::RequestFailed { error, .. } => {
                            state.passkey_error = Some(error.clone());
                        }
                        _ => {}
                    }
                    let _ = key;
                    return true;
                }
                if let Some((key, state)) = all
                    .iter_mut()
                    .find(|(_, s)| s.passkey_busy.as_ref().is_some_and(|(id, _)| id == request_id))
                {
                    let (_, job) = state.passkey_busy.take().unwrap();
                    match (update, job) {
                        (Update::AdminResult { .. }, PasskeyJob::Register(_)) => {
                            state.passkey_name.clear();
                            state.passkey_confirm_name = None;
                            state.passkey_error = None;
                            state.passkey_notice = Some("Passkey added. You can now sign in with Windows Hello.".into());
                            followup = Some((key.clone(), None));
                        }
                        (Update::AdminResult { .. }, PasskeyJob::Remove) => {
                            state.passkey_error = None;
                            state.passkey_notice = Some("Passkey removed.".into());
                            followup = Some((key.clone(), None));
                        }
                        (Update::AdminResult { .. }, PasskeyJob::Confirm(name)) => {
                            state.passkey_confirm_name = None;
                            state.passkey_error = None;
                            followup = Some((key.clone(), Some(name)));
                        }
                        (Update::RequestFailed { error, .. }, PasskeyJob::Register(name)) => {
                            if error == relay_protocol::CONFIRMATION_REQUIRED {
                                state.passkey_confirm_name = Some(name);
                                state.passkey_error = Some(friendly(error.clone()));
                            } else {
                                state.passkey_error = Some(friendly(error.clone()));
                            }
                        }
                        (Update::RequestFailed { error, .. }, _) => {
                            state.passkey_error = Some(friendly(error.clone()));
                        }
                        _ => {}
                    }
                    return true;
                }
                let Some(state) = all.values_mut().find(|state| state.pending_code == Some(*request_id)) else {
                    return false;
                };
                state.pending_code = None;
                match update {
                    Update::AdminResult { data, .. } => match data["code"].as_str() {
                        Some(code) => state.code = Some(code.to_owned()),
                        None => state.error = Some("The server's answer could not be read.".into()),
                    },
                    Update::RequestFailed { error, .. } => state.error = Some(friendly(error.clone())),
                    _ => {}
                }
                true
            });
            if let Some((key, retry_register)) = followup {
                let server_id = key.split('|').next().unwrap_or_default().to_owned();
                if let (Some(bootstrap), Some(url)) = (
                    core.server(&server_id).cloned(),
                    core.server_url(&server_id).map(str::to_owned),
                ) {
                    let origin = super::origin_of(&bootstrap, &url);
                    let next_id = core.request_id();
                    if let Some(name) = retry_register {
                        if send(
                            core,
                            &server_id,
                            Command::Passkey {
                                origin,
                                action: PasskeyAction::Register { name: name.clone() },
                                request_id: next_id,
                            },
                        )
                        .is_ok()
                        {
                            COMMUNITIES.with(|all| {
                                if let Some(state) = all.borrow_mut().get_mut(&key) {
                                    state.passkey_busy = Some((next_id, PasskeyJob::Register(name)));
                                }
                            });
                        }
                    } else if send(
                        core,
                        &server_id,
                        Command::Admin {
                            origin,
                            method: AdminMethod::Get,
                            path: "/api/passkeys".into(),
                            body: Value::Null,
                            request_id: next_id,
                        },
                    )
                    .is_ok()
                    {
                        COMMUNITIES.with(|all| {
                            if let Some(state) = all.borrow_mut().get_mut(&key) {
                                state.passkeys_loading = Some(next_id);
                            }
                        });
                    }
                }
            }
            matched
        }
        Update::BackupSaved { operation_id, path } => COMMUNITIES.with(|all| {
            let mut all = all.borrow_mut();
            let Some(state) = all.values_mut().find(|state| matches!(&state.export, Some(Save::Writing(id)) if id == operation_id)) else {
                return false;
            };
            state.export = None;
            state.notice = Some(format!("Your data was saved: {}", path.file_name().unwrap_or_default().to_string_lossy()));
            true
        }),
        Update::BackupFailed { operation_id, error, cancelled } => COMMUNITIES.with(|all| {
            let mut all = all.borrow_mut();
            let Some(state) = all.values_mut().find(|state| matches!(&state.export, Some(Save::Writing(id)) if id == operation_id)) else {
                return false;
            };
            state.export = None;
            if !cancelled {
                state.error = Some(friendly(error.clone()));
            }
            true
        }),
        _ => false,
    };
    if handled {
        push(core);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recovery_code_is_folded_away_and_hidden_for_account_only_logins() {
        let mut bootstrap = Bootstrap::default();
        let state = Community { code: Some("ABCD-EFGH".into()), ..Default::default() };
        let sections = community_sections(&bootstrap, &state);
        let code = sections.iter().find(|s| s.id == "relay-account-recovery").unwrap();
        assert!(code.advanced && code.actions[0].confirm.is_some());
        assert!(matches!(&code.blocks[0], Block::Code { text, .. } if text == "ABCD-EFGH"));
        bootstrap.account_login_only = true;
        assert!(community_sections(&bootstrap, &state).iter().all(|s| s.id != "relay-account-recovery"));
    }

    #[test]
    fn an_export_in_progress_disables_a_second_one() {
        let state = Community { export: Some(Save::Writing("op".into())), ..Default::default() };
        let sections = community_sections(&Bootstrap::default(), &state);
        let data = sections.iter().find(|s| s.id == "relay-account-data").unwrap();
        assert!(!data.actions[0].enabled);
    }

    #[test]
    fn passkeys_section_lists_existing_keys_with_remove_and_add_controls() {
        let state = Community {
            passkeys: Some(vec![serde_json::json!({
                "id": "pk1",
                "name": "Desk PC",
                "created_at": "2026-12-12"
            })]),
            passkey_name: "Laptop".into(),
            ..Default::default()
        };
        let sections = community_sections(&Bootstrap::default(), &state);
        let pk = sections.iter().find(|s| s.id == "relay-account-passkeys").unwrap();
        assert_eq!(pk.rows.len(), 1);
        assert_eq!(pk.rows[0].title, "Desk PC");
        assert_eq!(pk.rows[0].actions[0].id, "remove_passkey");
    }
}
