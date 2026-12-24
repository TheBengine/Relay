//! "Create a server on this PC" (`flow.open {kind: "host_setup"}`, row R41),
//! the relay-web form of the egui creation choices (`server_creation.rs`)
//! and the steps after "Create server":
//!
//! 1. Choose: server encryption and how friends connect, with the egui
//!    words (`server_creation::protection_*`, `route_*`, the iroh disclosure
//!    and the Tailscale requirements).
//! 2. `Command::CreateLocal` (the same new data folder and start the egui
//!    button uses), then `Update::LocalReady` or `LocalHostFailed`.
//! 3. The first account, in the join dialog's account step on
//!    http://127.0.0.1:4580 (`join::start_local`): registering carries the
//!    chosen protection as `initial_protection`, as egui does.
//! 4. The chosen way of connecting: it is saved as `pending_creation`
//!    for exactly this server. "Without extra accounts" starts at once
//!    (`Command::HostIroh`), and Tailscale signs in through Relay's built-in
//!    private network (`Command::HostEmbedded`) or an existing Tailscale app
//!    (`Command::HostTailscale`), then the plan is done.
//! 5. Ready: "Invite friends" turns the dialog into the invite dialog.
//!
//! Older servers kept on this PC are listed above the choices (egui
//! `other_local_servers`): "Open chosen server" sends `Command::OpenLocal`,
//! then `Update::LocalOpened` leads to the sign-in step (`join::start_opened`).

use super::super::super::{media, Core};
use super::join;
use crate::server_creation::{self as words, Choice};
use crate::network::{Command, Update};
use crate::relay_web::panel::{self, Action, Block, Field, FlowView, Variant};
use relay_fluxer_bridge::relay_host::ApiError;
use relay_protocol::ProtectionLevel;
use serde_json::Value;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct TailscaleState {
    pending: Option<mpsc::Receiver<Result<crate::embedded_network::Status, String>>>,
    result: Option<Result<crate::embedded_network::Status, String>>,
    last_poll: Option<Instant>,
    system_pending: Option<mpsc::Receiver<Result<crate::tailscale_connect::Status, String>>>,
    system_result: Option<Result<crate::tailscale_connect::Status, String>>,
}

impl TailscaleState {
    fn start_embedded(&mut self, ctx: &eframe::egui::Context, connect: bool) {
        if self.pending.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        if connect {
            self.result = None;
        }
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let result = if connect {
                crate::embedded_network::connect()
            } else {
                crate::embedded_network::status()
            };
            let _ = sender.send(result);
            wake.request_repaint();
        });
    }

    fn check_system(&mut self, ctx: &eframe::egui::Context) {
        if self.system_pending.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.system_pending = Some(receiver);
        self.system_result = None;
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(crate::tailscale_connect::check());
            wake.request_repaint();
        });
    }

    fn auth_url(&self) -> Option<&str> {
        let Ok(status) = self.result.as_ref()? else {
            return None;
        };
        if status.phase != "needs_login" {
            return None;
        }
        status
            .auth_url
            .as_deref()
            .filter(|url| crate::embedded_network::valid_auth_url(url))
    }

    fn system_address(&self) -> Option<&str> {
        let Ok(status) = self.system_result.as_ref()? else {
            return None;
        };
        status
            .address
            .as_deref()
            .filter(|addr| crate::tailscale_connect::valid_address(addr))
    }
}

pub(super) enum Step {
    Choose,
    /// `CreateLocal` went out; waiting for the server to answer.
    Starting,
    /// `OpenLocal` went out for an older server of this PC.
    Opening { server_id: String },
    /// The first account (or signing in, when the server already has one).
    Account(Box<join::Join>),
    /// `HostIroh`, `HostEmbedded` or `HostTailscale` went out for this server.
    Sharing { server_id: String, tailscale: bool },
    /// Waiting for Tailscale sign-in before starting Tailscale sharing.
    TailscaleConnect { server_id: String, state: Box<TailscaleState> },
    /// The way of connecting did not start; the plan stays saved.
    ShareFailed { server_id: String, error: String },
    /// Done. `server_id` is the new server; `shared` says friends can be invited.
    Ready { server_id: String, shared: bool },
}

pub(super) struct HostSetup {
    advanced: bool,
    protection: ProtectionLevel,
    route: Choice,
    /// The older server chosen in the list, and whether one was opened
    /// (then nothing is created or shared, only signed in to).
    older: String,
    opened: bool,
    pub(super) step: Step,
    error: Option<String>,
    /// Landing + login details captured once the owner signed in, handed to
    /// the start page when this flow (or the post-setup invite dialog) ends.
    pub(super) done_info: Option<Value>,
}

fn route_value(route: Choice) -> &'static str {
    match route {
        Choice::Iroh => "iroh",
        Choice::Tailscale => "tailscale",
    }
}

fn protection_value(level: ProtectionLevel) -> &'static str {
    match level {
        ProtectionLevel::Protected => "protected",
        ProtectionLevel::Open => "open",
    }
}

pub(super) fn start() -> HostSetup {
    // egui's recommendation: encryption on, connecting without extra accounts.
    // When iroh is missing the choice is shown as unavailable, never swapped.
    HostSetup {
        advanced: false,
        protection: ProtectionLevel::Protected,
        route: Choice::Iroh,
        older: String::new(),
        opened: false,
        step: Step::Choose,
        error: None,
        done_info: None,
    }
}

pub(super) fn input(host: &mut HostSetup, field: &str, value: &Value) -> Result<(), ApiError> {
    if let Step::Account(join) = &mut host.step {
        return join::input(join, field, value);
    }
    if !matches!(host.step, Step::Choose) {
        return Err(ApiError::field("field", "This step has nothing to fill in."));
    }
    let text = value.as_str().ok_or_else(|| ApiError::field(field, "Expected text."))?;
    match field {
        "protection" => {
            host.protection = match text {
                "protected" => ProtectionLevel::Protected,
                "open" => ProtectionLevel::Open,
                _ => return Err(ApiError::field(field, "Unknown choice.")),
            }
        }
        "older" => {
            if !older_servers().iter().any(|s| s.server_id == text) {
                return Err(ApiError::field(field, "Choose one of the listed servers."));
            }
            host.older = text.to_owned();
        }
        "route" => {
            host.route = match text {
                "iroh" => Choice::Iroh,
                "tailscale" => Choice::Tailscale,
                _ => return Err(ApiError::field(field, "Unknown choice.")),
            }
        }
        _ => return Err(ApiError::field("field", "This step has no such field.")),
    }
    host.error = None;
    Ok(())
}

fn send(core: &Core, command: Command) -> Result<(), String> {
    core.send(command).map_err(|refused| {
        refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.").to_owned()
    })
}

/// Before a new local server starts, the older ones in the community list
/// are remembered so they can be opened again (egui `remember_current_local`).
fn remember_current_local() -> Result<(), String> {
    let saved: Vec<crate::community::SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    for community in &saved {
        if community.url == join::LOCAL_URL && crate::local_host::community_directory(&community.server_id).is_ok() {
            crate::local_host::remember_community(community)?;
        }
    }
    Ok(())
}

/// Servers kept on this PC other than the one in the community list now
/// (egui `other_local_servers`). Unreadable folders just leave the list out.
fn older_servers() -> Vec<crate::community::SavedCommunity> {
    let current = media::prefs_get::<Vec<crate::community::SavedCommunity>>("communities")
        .unwrap_or_default()
        .into_iter()
        .find(|c| c.url == join::LOCAL_URL)
        .map(|c| c.server_id);
    crate::local_host::saved_communities()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| Some(&s.server_id) != current.as_ref())
        .collect()
}

/// egui `open_local_server`.
fn open_older(core: &mut Core, host: &mut HostSetup) {
    host.error = None;
    if !older_servers().iter().any(|s| s.server_id == host.older) {
        host.error = Some("Choose one of the listed servers.".into());
        return;
    }
    if let Err(error) = remember_current_local() {
        host.error = Some(error);
        return;
    }
    let Some(server) = crate::local_host::server_binary() else {
        host.error = Some("The bundled server is missing. Reinstall Relay to restore it.".into());
        return;
    };
    match send(core, Command::OpenLocal { server, server_id: host.older.clone() }) {
        Ok(()) => host.step = Step::Opening { server_id: host.older.clone() },
        Err(error) => host.error = Some(error),
    }
}

fn create(core: &mut Core, host: &mut HostSetup) {
    host.error = None;
    if host.route == Choice::Iroh && !crate::iroh_route::available() {
        host.error = Some(words::IROH_UNAVAILABLE.into());
        return;
    }
    let Some(server) = crate::local_host::server_binary() else {
        host.error = Some("The bundled server is missing. Reinstall Relay to restore it.".into());
        return;
    };
    if let Err(error) = remember_current_local() {
        host.error = Some(error);
        return;
    }
    let request = uuid::Uuid::new_v4().to_string();
    match send(core, Command::CreateLocal { server, request }) {
        Ok(()) => host.step = Step::Starting,
        Err(error) => host.error = Some(error),
    }
}

fn start_iroh(core: &mut Core, host: &mut HostSetup, server_id: String) {
    let command = crate::local_host::server_binary()
        .ok_or_else(|| "Extract the complete Relay package before hosting.".to_owned())
        .and_then(|server| Ok(Command::HostIroh { server, data: crate::local_host::data_directory()?, alone: false }));
    match command.and_then(|command| send(core, command)) {
        Ok(()) => host.step = Step::Sharing { server_id, tailscale: false },
        Err(error) => host.step = Step::ShareFailed { server_id, error },
    }
}

fn start_embedded_tailscale(core: &mut Core, host: &mut HostSetup, server_id: String, address: String) {
    let command = crate::local_host::server_binary()
        .ok_or_else(|| "Extract the complete Relay package before hosting.".to_owned())
        .and_then(|server| Ok(Command::HostEmbedded { server, data: crate::local_host::data_directory()?, address }));
    match command.and_then(|command| send(core, command)) {
        Ok(()) => host.step = Step::Sharing { server_id, tailscale: true },
        Err(error) => host.step = Step::ShareFailed { server_id, error },
    }
}

fn start_system_tailscale(core: &mut Core, host: &mut HostSetup, server_id: String, address: String) {
    if !crate::tailscale_connect::valid_address(&address) {
        host.step = Step::ShareFailed {
            server_id,
            error: "Tailscale returned an invalid address.".into(),
        };
        return;
    }
    let command = crate::local_host::server_binary()
        .ok_or_else(|| "Extract the complete Relay package before hosting.".to_owned())
        .and_then(|server| Ok(Command::HostTailscale { server, data: crate::local_host::data_directory()?, address }));
    match command.and_then(|command| send(core, command)) {
        Ok(()) => host.step = Step::Sharing { server_id, tailscale: true },
        Err(error) => host.step = Step::ShareFailed { server_id, error },
    }
}

fn begin_tailscale(core: &Core, host: &mut HostSetup, server_id: String) {
    let mut state = Box::new(TailscaleState::default());
    state.start_embedded(core.repaint_context(), true);
    host.step = Step::TailscaleConnect { server_id, state };
}

/// egui `remember_creation_route`: the plan, bound to this exact server.
fn save_plan(server_id: &str, route: Choice) {
    if let Some(plan) = words::Pending::new(server_id, route, words::now_secs()) {
        if let Err(error) = media::prefs_set("pending_creation", &plan) {
            log_line!("bridge", "the chosen way of connecting was not saved: {error}");
        }
    }
}

/// egui `clear_creation_plan`: only this server's own plan is removed.
fn clear_plan(server_id: &str) {
    let plan: Option<words::Pending> = media::prefs_get("pending_creation");
    if plan.is_some_and(|plan| plan.server_id == server_id) {
        if let Err(error) = media::prefs_set("pending_creation", &Value::Null) {
            log_line!("bridge", "the finished plan was not cleared: {error}");
        }
    }
}

/// The first account exists and Relay is signed in to the new server.
fn signed_in(core: &mut Core, host: &mut HostSetup, server_id: String) {
    if host.opened {
        host.step = Step::Ready { server_id, shared: false };
        return;
    }
    save_plan(&server_id, host.route);
    match host.route {
        Choice::Iroh => start_iroh(core, host, server_id),
        Choice::Tailscale => begin_tailscale(core, host, server_id),
    }
}

/// A button. `Ok(Some(server_id))` asks the caller to open the invite dialog
/// for that server in place of this one; `Ok(None)` with `close` ends it.
pub(super) enum Outcome {
    Stay,
    Close,
    Invite(String),
}

pub(super) fn action(core: &mut Core, host: &mut HostSetup, action: &str) -> Result<Outcome, ApiError> {
    if let Step::Account(join) = &mut host.step {
        if action == "cancel_own" {
            return Ok(Outcome::Close);
        }
        // The account step closes only by signing in, which `on_update` sees.
        join::action(core, join, action)?;
        return Ok(Outcome::Stay);
    }
    match (action, &mut host.step) {
        ("advanced", Step::Choose) => host.advanced = true,
        ("create", Step::Choose) => create(core, host),
        ("open_older", Step::Choose) => open_older(core, host),
        ("cancel", Step::Choose) | ("done", Step::Ready { .. }) => return Ok(Outcome::Close),
        ("tailscale_sign_in", Step::TailscaleConnect { state, .. }) => {
            if let Some(auth) = state.auth_url().map(str::to_owned) {
                core.open_in_browser(&auth);
            }
        }
        ("retry_tailscale", Step::TailscaleConnect { state, .. }) => {
            host.error = None;
            state.start_embedded(core.repaint_context(), true);
        }
        ("check_system_tailscale", Step::TailscaleConnect { state, .. }) => {
            host.error = None;
            state.check_system(core.repaint_context());
        }
        ("start_system_tailscale", Step::TailscaleConnect { server_id, state }) => {
            if let Some(address) = state.system_address().map(str::to_owned) {
                let server_id = server_id.clone();
                start_system_tailscale(core, host, server_id, address);
            }
        }
        ("later", Step::TailscaleConnect { server_id, .. }) => {
            let server_id = server_id.clone();
            clear_plan(&server_id);
            host.step = Step::Ready { server_id, shared: false };
        }
        ("retry", Step::ShareFailed { server_id, .. }) => {
            let server_id = server_id.clone();
            match host.route {
                Choice::Iroh => start_iroh(core, host, server_id),
                Choice::Tailscale => begin_tailscale(core, host, server_id),
            }
        }
        // egui "Decide later": the server stays as it is, the plan is dropped.
        ("later", Step::ShareFailed { server_id, .. }) => {
            let server_id = server_id.clone();
            clear_plan(&server_id);
            host.step = Step::Ready { server_id, shared: false };
        }
        ("invite", Step::Ready { server_id, .. }) => return Ok(Outcome::Invite(server_id.clone())),
        _ => return Err(ApiError::field("action", "This button is not part of this step.")),
    }
    Ok(Outcome::Stay)
}

/// Answers from Relay's core. Returns (changed, close).
pub(super) fn on_update(core: &mut Core, host: &mut HostSetup, update: &Update) -> (bool, bool) {
    match (&mut host.step, update) {
        (Step::Starting, Update::LocalReady { setup_required, .. }) => {
            let join = join::start_local(core, *setup_required, host.protection);
            host.step = Step::Account(Box::new(join));
            (true, false)
        }
        (Step::Opening { server_id }, Update::LocalOpened(saved)) if &saved.server_id == server_id => {
            // egui `local_server_opened`: the loopback slot now means this server.
            let mut communities: Vec<crate::community::SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
            communities.retain(|entry| entry.url != saved.url);
            communities.push(saved.clone());
            if let Err(error) = media::prefs_set("communities", &communities) {
                log_line!("bridge", "the opened server was not remembered: {error}");
            }
            host.opened = true;
            host.step = Step::Account(Box::new(join::start_opened(core, saved)));
            // Still signed in there from before: no need to type anything.
            let known = crate::credential_vault::load(&saved.url).ok().flatten();
            if known.is_some_and(|login| login.server_id.as_ref() == Some(&saved.server_id)) {
                let resume = Command::Resume { url: saved.url.clone(), expected_server_id: Some(saved.server_id.clone()) };
                if let Err(error) = send(core, resume) {
                    log_line!("bridge", "the opened server's sign-in did not start: {error}");
                }
            }
            (true, false)
        }
        (Step::Starting | Step::Opening { .. }, Update::LocalHostFailed(error)) => {
            host.error = Some(error.clone());
            host.step = Step::Choose;
            (true, false)
        }
        (Step::Account(join), _) => {
            let signed_in_to = match update {
                // `join::on_update` ends the step only for its own address.
                Update::Connected { bootstrap, .. } | Update::AccountLoginComplete { bootstrap, .. } => {
                    Some(bootstrap.server_id.clone())
                }
                _ => None,
            };
            // Opened again with the login saved for it, not by the form.
            let opened_again = host.opened
                && signed_in_to.is_some()
                && signed_in_to == join.form.setup.saved_server_id;
            let (changed, done) = join::on_update(core, join, update);
            let done = done || opened_again;
            match signed_in_to.filter(|_| done) {
                Some(server_id) => {
                    host.done_info = join.landing.take();
                    signed_in(core, host, server_id);
                    (true, false)
                }
                None => (changed, false),
            }
        }
        (Step::Sharing { server_id, tailscale: false }, Update::IrohReady { .. })
        | (Step::Sharing { server_id, tailscale: true }, Update::TailscaleReady { .. }) => {
            let server_id = server_id.clone();
            clear_plan(&server_id);
            host.step = Step::Ready { server_id, shared: true };
            (true, false)
        }
        (Step::Sharing { server_id, .. }, Update::LocalHostFailed(error)) => {
            host.step = Step::ShareFailed { server_id: server_id.clone(), error: error.clone() };
            (true, false)
        }
        _ => (false, false),
    }
}

pub(super) fn tick(core: &mut Core, host: &mut HostSetup) -> bool {
    match &mut host.step {
        Step::Account(join) => join::tick(core, join),
        Step::TailscaleConnect { server_id, state } => {
            let mut changed = false;
            let mut ready_address: Option<String> = None;
            if let Some(rx) = &state.pending {
                match rx.try_recv() {
                    Ok(result) => {
                        if let Ok(status) = &result {
                            if status.phase == "ready" {
                                ready_address = status.address.clone();
                            }
                        }
                        state.result = Some(result);
                        state.pending = None;
                        state.last_poll = Some(Instant::now());
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        state.pending = None;
                        state.result = Some(Err("The private connection check stopped.".into()));
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            if let Some(rx) = &state.system_pending {
                match rx.try_recv() {
                    Ok(result) => {
                        state.system_result = Some(result);
                        state.system_pending = None;
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        state.system_pending = None;
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            if let Some(address) = ready_address {
                let server_id = server_id.clone();
                start_embedded_tailscale(core, host, server_id, address);
                return true;
            }
            let should_poll = state.pending.is_none()
                && state.last_poll.is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
                && state.result.as_ref().is_some_and(|r| {
                    r.as_ref()
                        .is_ok_and(|s| matches!(s.phase.as_str(), "connecting" | "needs_login"))
                });
            if should_poll {
                state.start_embedded(core.repaint_context(), false);
            }
            changed
        }
        _ => false,
    }
}

fn choice(value: &str, label: &str, description: &str, disabled: bool) -> panel::Choice {
    panel::Choice { value: value.into(), label: label.into(), description: Some(description.into()), disabled }
}

fn choose_view(host: &HostSetup, view: &mut FlowView) {
    choose_options(host, view, crate::iroh_route::available());
}

fn choose_options(host: &HostSetup, view: &mut FlowView, iroh_available: bool) {
    let older = older_servers();
    view.step = Some("Already have a server elsewhere? Go back and choose Sign in to a server.".into());
    if !older.is_empty() {
        let options = older
            .iter()
            .map(|s| {
                let duplicate = older.iter().filter(|o| o.name.eq_ignore_ascii_case(&s.name)).count() > 1;
                let label = if duplicate {
                    format!("{} · {}", s.name, s.server_id.get(..8).unwrap_or(&s.server_id))
                } else {
                    s.name.clone()
                };
                choice(&s.server_id, &label, "Kept on this PC. Opening it stops the server that runs now; its data is kept.", false)
            })
            .collect();
        view.fields.push(Field::Choice {
            id: "older".into(),
            label: "Servers hosted on this PC".into(),
            value: host.older.clone(),
            options,
            error: None,
        });
        view.actions.push(Action::new("open_older", "Open local server", Variant::Secondary).enabled(!host.older.is_empty()));
    }
    let simple = !host.advanced && iroh_available
        && host.protection == ProtectionLevel::Protected && host.route == Choice::Iroh;
    if simple {
        view.blocks.push(Block::Text {
            text: "This PC hosts your encrypted server. Keep Relay running so friends can join by invitation.".into(),
        });
        view.blocks.push(Block::Note { text: words::IROH_DISCLOSURE.into() });
        view.blocks.push(Block::Note {
            text: "Creating the server switches Relay to it, and a call you are in ends.".into(),
        });
        view.actions.push(Action::new("cancel", "Cancel", Variant::Secondary));
        view.actions.push(Action::new("advanced", "Advanced settings", Variant::Secondary));
        view.actions.push(Action::new("create", "Create server", Variant::Primary));
        return;
    }
    view.blocks.push(Block::Text {
        text: "Your existing servers are kept. One local server runs at a time on this PC.".into(),
    });
    view.blocks.push(Block::Note { text: words::SCOPE.into() });
    view.fields.push(Field::Choice {
        id: "protection".into(),
        label: "Server encryption".into(),
        value: protection_value(host.protection).into(),
        options: [ProtectionLevel::Protected, ProtectionLevel::Open]
            .into_iter()
            .map(|level| {
                choice(protection_value(level), words::protection_title(level), words::protection_reads(level), false)
            })
            .collect(),
        error: None,
    });
    // The words under each way, so they sit with the choice: egui shows
    // the iroh disclosure and the Tailscale requirements in the same place.
    let route_about = |route: Choice| match route {
        Choice::Iroh if !iroh_available => format!("{} {}", words::route_about(route), words::IROH_UNAVAILABLE),
        Choice::Iroh => format!("{} {}", words::route_about(route), words::route_note(route).unwrap_or_default()),
        Choice::Tailscale => format!(
            "{} {}",
            words::route_about(route),
            words::TAILSCALE_REQUIREMENTS.join(" "),
        ),
    };
    view.fields.push(Field::Choice {
        id: "route".into(),
        label: "How friends connect".into(),
        value: route_value(host.route).into(),
        options: [Choice::Iroh, Choice::Tailscale]
            .into_iter()
            .map(|route| {
                let unusable = route == Choice::Iroh && !iroh_available;
                choice(route_value(route), words::route_title(route), &route_about(route), unusable)
            })
            .collect(),
        error: None,
    });
    view.blocks.push(Block::Note {
        text: "Creating the server switches Relay to it, and a call you are in ends.".into(),
    });
    view.actions.push(Action::new("cancel", "Cancel", Variant::Secondary));
    view.actions.push(Action::new("create", "Create server", Variant::Primary));
}

pub(super) fn view(host: &HostSetup) -> FlowView {
    let title = if host.opened || matches!(host.step, Step::Opening { .. }) {
        "Open a server on this PC"
    } else {
        "Host a server on this PC"
    };
    let mut view = FlowView { title: title.into(), ..Default::default() };
    match &host.step {
        Step::Choose => choose_view(host, &mut view),
        Step::Opening { .. } => {
            view.blocks.push(Block::Status { text: "Opening your server…".into(), busy: true });
        }
        Step::Starting => {
            view.blocks.push(Block::Status { text: "Starting your server…".into(), busy: true });
            view.blocks.push(Block::Note { text: "This takes a few seconds the first time.".into() });
        }
        Step::Account(join) => {
            let mut inner = join::view(join);
            // The choices belong to a new server, not to an older one opened again.
            if !host.opened {
                inner.blocks.insert(
                    0,
                    Block::Note {
                        text: words::summary(words::Choices { protection: host.protection, route: host.route }),
                    },
                );
            }
            return inner;
        }
        Step::Sharing { tailscale, .. } => {
            if *tailscale {
                view.blocks.push(Block::Status { text: "Setting up Tailscale sharing for your server…".into(), busy: true });
                view.blocks.push(Block::Note { text: "Relay may briefly restart your server. Your account, channels, history and encryption keys stay.".into() });
            } else {
                view.blocks.push(Block::Status { text: "Letting friends connect without extra accounts…".into(), busy: true });
                view.blocks.push(Block::Note { text: words::IROH_DISCLOSURE.into() });
            }
        }
        Step::TailscaleConnect { state, .. } => {
            view.blocks.push(Block::Text {
                text: "Relay uses Tailscale to connect you privately. First time, sign in with your Tailscale account in the browser. No separate app is needed.".into(),
            });
            let waiting = state.pending.is_some()
                || state.result.as_ref().is_some_and(|r| {
                    r.as_ref()
                        .is_ok_and(|s| matches!(s.phase.as_str(), "connecting" | "needs_login"))
                });
            match &state.result {
                Some(Err(error)) => {
                    view.blocks.push(Block::Error { text: error.clone() });
                }
                Some(Ok(status)) if status.phase == "needs_login" => {
                    view.blocks.push(Block::Status {
                        text: "Finish signing in with Tailscale in your browser, then come back here. Relay continues automatically.".into(),
                        busy: true,
                    });
                    if state.auth_url().is_some() {
                        view.actions.push(Action::new(
                            "tailscale_sign_in",
                            "Sign in with Tailscale",
                            Variant::Primary,
                        ));
                    }
                }
                Some(Ok(status)) if status.phase == "ready" => {
                    view.blocks.push(Block::Success { text: "Signed in to Tailscale.".into() });
                }
                Some(Ok(status)) if matches!(status.phase.as_str(), "error" | "stopped") => {
                    view.blocks.push(Block::Error { text: status.message.clone() });
                }
                _ => {
                    view.blocks.push(Block::Status {
                        text: "Preparing your Tailscale connection…".into(),
                        busy: true,
                    });
                }
            }
            if !waiting {
                view.actions.push(Action::new("retry_tailscale", "Try again", Variant::Primary));
            }
            if state.system_pending.is_some() {
                view.blocks.push(Block::Status {
                    text: "Checking installed Tailscale…".into(),
                    busy: true,
                });
            } else if let Some(result) = &state.system_result {
                match result {
                    Ok(status) if status.address.is_some() => {
                        view.blocks.push(Block::Success { text: status.message.clone() });
                        view.actions.push(Action::new(
                            "start_system_tailscale",
                            "Start with installed Tailscale",
                            Variant::Primary,
                        ));
                    }
                    Ok(status) => view.blocks.push(Block::Note { text: status.message.clone() }),
                    Err(error) => view.blocks.push(Block::Error { text: error.clone() }),
                }
            } else {
                view.actions.push(Action::new(
                    "check_system_tailscale",
                    "Use installed Tailscale",
                    Variant::Secondary,
                ));
            }
            view.actions.push(Action::new("later", "Decide later", Variant::Secondary));
        }
        Step::ShareFailed { error, .. } => {
            view.blocks.push(Block::Warning {
                title: "The connection you chose did not start".into(),
                text: "Relay could not start it. Your server, account and invitations are unchanged.".into(),
            });
            view.blocks.push(Block::Error { text: error.clone() });
            view.actions.push(Action::new("later", "Decide later", Variant::Secondary));
            view.actions.push(Action::new("retry", "Try again", Variant::Primary));
        }
        Step::Ready { shared, .. } => {
            view.blocks.push(Block::Success { text: "Your server is ready.".into() });
            if host.opened {
                view.blocks.push(Block::Text { text: "You're signed in to it again.".into() });
                view.actions.push(Action::new("done", "Done", Variant::Primary));
            } else if !*shared {
                view.blocks.push(Block::Text {
                    text: "Your server is running on this PC. You can set up internet sharing later when you are ready to invite friends.".into(),
                });
                view.actions.push(Action::new("done", "Done", Variant::Primary));
            } else {
                view.blocks.push(Block::Text { text: "Invite friends with a link they can open in any chat.".into() });
                view.actions.push(Action::new("done", "Later", Variant::Secondary));
                view.actions.push(Action::new("invite", "Invite friends", Variant::Primary));
            }
        }
    }
    if let Some(error) = &host.error {
        view.blocks.push(Block::Error { text: error.clone() });
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_start_on_the_egui_recommendation_and_take_page_values() {
        let mut host = start();
        let mut simple = FlowView::default();
        choose_options(&host, &mut simple, true);
        assert!(simple.actions.iter().any(|a| a.id == "advanced"));
        assert!(!simple.fields.iter().any(|f| matches!(f, Field::Choice {id,..} if id == "route")));
        assert!(simple.blocks.iter().any(|b| matches!(b, Block::Note {text} if text == words::IROH_DISCLOSURE)));
        host.advanced = true;
        let view = view(&host);
        let values: Vec<_> = view
            .fields
            .iter()
            .map(|f| match f {
                Field::Choice { id, value, .. } => (id.as_str(), value.as_str()),
                _ => ("", ""),
            })
            .collect();
        assert_eq!(values, [("protection", "protected"), ("route", "iroh")]);
        assert!(view.actions.iter().any(|a| a.id == "create"));

        host.protection = ProtectionLevel::Open;
        host.route = Choice::Tailscale;
        let view = super::view(&host);
        let tailscale_words = view.fields.iter().any(|f| {
            matches!(f, Field::Choice { options, .. } if options.iter().any(|o| o.description.as_deref().is_some_and(|d| d.contains("own Tailscale account"))))
        });
        assert!(tailscale_words);
    }

    #[test]
    fn unknown_choices_are_refused() {
        let mut host = start();
        assert!(matches!(host.step, Step::Choose));
        let refused = |host: &mut HostSetup, field: &str, value: &str| input(host, field, &Value::from(value)).is_err();
        assert!(refused(&mut host, "protection", "half"));
        assert!(refused(&mut host, "route", "carrier-pigeon"));
        assert!(!refused(&mut host, "route", "tailscale"));
        assert_eq!(host.route, Choice::Tailscale);
    }

    #[test]
    fn ready_offers_invite_only_when_friends_can_connect() {
        let mut host = start();
        host.step = Step::Ready { server_id: "s1".into(), shared: true };
        assert!(view(&host).actions.iter().any(|a| a.id == "invite"));
        host.step = Step::Ready { server_id: "s1".into(), shared: false };
        assert!(!view(&host).actions.iter().any(|a| a.id == "invite"));
    }

    #[test]
    fn tailscale_connect_offers_sign_in_and_never_mentions_classic() {
        let mut state = Box::new(TailscaleState::default());
        state.result = Some(Ok(crate::embedded_network::Status {
            phase: "needs_login".into(),
            message: String::new(),
            auth_url: Some("https://login.tailscale.com/a/host".into()),
            address: None,
        }));
        let mut host = start();
        host.step = Step::TailscaleConnect { server_id: "s1".into(), state };
        let shown = view(&host);
        assert!(shown.actions.iter().any(|a| a.id == "tailscale_sign_in"));
        assert!(!serde_json::to_string(&shown).unwrap().to_lowercase().contains("classic"));
        let choose = view(&start());
        let choose_json = serde_json::to_string(&choose).unwrap();
        assert!(!choose_json.to_lowercase().contains("classic"));
        assert!(choose_json.contains("Sign in to a server"));
        assert_eq!(choose.title, "Host a server on this PC");
    }
}
