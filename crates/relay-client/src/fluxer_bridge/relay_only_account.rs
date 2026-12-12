//! The Account panel (`panel: "account"`, rows R54, R56 and R58), shown at
//! the end of Fluxer's "My Account" security tab:
//!
//! - Relay account: the shared account service (`central_account.rs`), with
//!   the same Controller the classic window uses. Sign in opens the person's
//!   browser; "Stay signed in on this PC" and sign out behave as in
//!   `central_account_ui.rs`, including forgetting saved community logins
//!   when a different Relay account signs in.
//! - Community password recovery code for the selected community.
//! - Download my data from the selected community (Relay opens the save
//!   dialog and writes the ZIP; the page never names a path).
//!
//! Fluxer's own security screens (password, authenticator, sessions) are
//! wired to Relay's routes by the people area and are not repeated here.

use super::super::{media, Core};
use crate::central_account::{Account, Controller};
use crate::network::{AdminMethod, Command, Update};
use crate::relay_web::panel::{Action, Block, PanelView, Section, Variant};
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

/// Per community and account: the recovery code just issued and the export.
#[derive(Default)]
struct Community {
    pending_code: Option<u64>,
    /// Shown once on this page and never saved.
    code: Option<String>,
    export: Option<Save>,
    error: Option<String>,
    notice: Option<String>,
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
    ACCOUNT.with(|account| run(account.borrow_mut().controller.get_or_insert_with(Controller::default)))
}

/// The signed-in Relay account, for other parts of the new window.
pub(crate) fn relay_account() -> Option<Account> {
    with_controller(|controller| controller.account.clone())
}

fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

fn friendly(error: String) -> String {
    if error == relay_protocol::CONFIRMATION_REQUIRED {
        "Relay must confirm it's you first. Sign in to this community again, then try once more within ten minutes.".into()
    } else {
        error
    }
}

/// Every community login this PC may hold, as egui's `account_session_urls`.
fn session_urls(core: &Core) -> Vec<String> {
    let saved: Vec<crate::community::SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    let people = with_controller(|controller| controller.provider.as_ref().and_then(|provider| provider.people_url().ok()));
    let mut urls: Vec<String> = saved.into_iter().map(|saved| saved.url).chain(core.urls.values().cloned()).chain(people).collect();
    urls.sort();
    urls.dedup();
    urls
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
    if let Some(account) = &controller.account {
        let handle = format!("@{}", account.handle);
        section.blocks.push(Block::Code { text: handle.clone(), copy: Some(handle) });
        section.blocks.push(Block::Link { text: "Manage password, authenticator and recovery".into(), url: provider.management_url() });
        section.actions.push(
            Action::new("sign_out", "Sign out of Relay", Variant::Secondary)
                .enabled(state.cleaning.is_none())
                .confirm("Sign out of Relay?", "Relay forgets your Relay account and the saved logins of its servers on this PC.", "Sign out", None),
        );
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
        section.actions.push(Action::new("sign_in", "Sign in to Relay account", Variant::Primary).enabled(state.cleaning.is_none()));
    }
    if state.cleaning.is_some() {
        section.blocks.push(Block::Status { text: "Removing the previous account's saved logins…".into(), busy: true });
    }
    for problem in [controller.error.map(str::to_owned), state.cleanup_error.clone()].into_iter().flatten() {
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
    Ok(view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap)))
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default();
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
    let chosen = selected_bootstrap(core, community);
    Ok(view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap)))
}

fn forget_sessions(core: &mut Core) {
    let urls = session_urls(core);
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
        "recovery_code" | "download_data" => {
            let (bootstrap, url) = chosen.clone().ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
            let key = scope(&bootstrap);
            let mut state = COMMUNITIES.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
            let result = community_action(core, &bootstrap, &url, &mut state, &action);
            COMMUNITIES.with(|all| all.borrow_mut().insert(key, state));
            result?;
        }
        _ => return Err(ApiError::field("action", "Unknown button.")),
    }
    Ok(view(core, chosen.as_ref().map(|(bootstrap, _)| bootstrap)))
}

fn community_action(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Community, action: &str) -> Result<(), ApiError> {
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

fn send(core: &mut Core, server_id: &str, command: Command) -> Result<(), ApiError> {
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
            let needs_cleanup = controller.account.as_ref().is_some_and(|account| {
                account_changed || previous.as_ref().is_none_or(|(issuer, subject)| issuer != &account.issuer || subject != &account.subject)
            });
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
            core.repaint_context().open_url(eframe::egui::OpenUrl::new_tab(url.as_str()));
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
    let handled = friends || match update {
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
        Update::AdminResult { request_id, .. } | Update::RequestFailed { request_id, .. } => COMMUNITIES.with(|all| {
            let mut all = all.borrow_mut();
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
        }),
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
        assert!(!sections[0].actions[0].enabled);
    }
}
