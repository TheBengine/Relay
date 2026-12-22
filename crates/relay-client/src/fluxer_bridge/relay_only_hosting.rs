//! The Hosting panel (`panel: "hosting"`, rows R42 and R46) in Server
//! settings: the egui "Hosting status" section (`admin_ui.rs`) with Stop and
//! Start server for this PC's hosted server, the "Find on my local network"
//! switch (`lan_host_ui.rs`, same wording and the same rule that a saved
//! choice is never shown as running) and the server id from "Server details".
//! Administrators only, as in egui.

use super::super::Core;
use crate::lan_host::{self, Standing};
use crate::network::{AdminMethod, Command, Update};
use crate::relay_web::panel::{Action, Block, Field, PanelView, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::{Bootstrap, PERMISSION_ADMIN};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;

pub(super) const PANEL: &str = "hosting";
const METADATA: &str = "/api/admin/metadata";

#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Metadata,
    Shutdown,
}

#[derive(Default)]
struct Hosting {
    guild_id: Option<String>,
    metadata: Option<Value>,
    pending: Option<(u64, Asked)>,
    /// `StopLocal` went to the network worker; its answer is `LocalStopped`.
    stopping_local: bool,
    /// `RestoreLocal` or `RestoreHandoverHost` went out; waiting for the server.
    starting_local: bool,
    /// `HostIroh` went out; waiting for `IrohReady`.
    sharing: bool,
    /// This PC's server was stopped and can be started again from here.
    stopped_local: bool,
    error: Option<String>,
    notice: Option<String>,
    lan_error: Option<String>,
}

thread_local! {
    static HOSTING: RefCell<HashMap<String, Hosting>> = RefCell::new(HashMap::new());
}

fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

/// What this PC knows about a server it hosts: `None` for another machine's.
struct Local {
    /// Sharing through Relay's built-in Tailscale is on for it.
    tailscale: bool,
    /// It was started on the installed Tailscale app's address.
    tailscale_app: bool,
    /// Sharing without accounts (iroh) is on for it.
    iroh: bool,
    /// This copy of Relay can share without accounts.
    can_share: bool,
    /// The local network switch: saved choice and what the running server uses.
    lan: Option<(bool, crate::local_host::LanActual)>,
}

fn local(url: &str, server_id: &str, metadata: Option<&Value>) -> Option<Local> {
    if !crate::local_host::is_local_url(url) {
        return None;
    }
    let ids = metadata.and_then(|metadata| Some((metadata.get("server_id")?.as_str()?, metadata.get("instance_id")?.as_str()?)));
    let lan = ids.and_then(|(server_id, instance_id)| {
        let data = crate::local_host::data_directory().ok()?;
        Some((crate::local_host::lan_choice(&data), crate::local_host::lan_actual(&data, server_id, instance_id)))
    });
    let tailscale = crate::embedded_network::hosted_status(server_id).is_some();
    Some(Local {
        tailscale,
        // A built-in address that is not connected right now is not the app's.
        tailscale_app: !tailscale
            && crate::local_host::embedded_address(server_id).is_none()
            && crate::local_host::shared_address(server_id).is_some(),
        iroh: crate::iroh_route::hosted_status(server_id).is_some(),
        can_share: crate::iroh_route::available(),
        lan,
    })
}

/// The line under the status, as in egui's `sharing_status`.
fn sharing_line(local: &Local) -> &'static str {
    match (local.tailscale || local.tailscale_app, local.iroh) {
        (false, false) => "Only this PC can join.",
        (false, true) => "Friends can join without extra accounts.",
        (true, false) => "Friends can join through Tailscale.",
        (true, true) => "Friends can join through Tailscale and without extra accounts.",
    }
}

/// Said before a server that nobody else reaches is shared.
pub(super) const RESTARTS: &str =
    "Your server restarts for a moment. Leave a call on it first. Messages, accounts and settings are kept.";

/// Turning on the account-free way in, and letting go of Tailscale after it.
fn sharing_actions(local: &Local, busy: bool) -> Vec<Action> {
    if !local.can_share {
        return Vec::new();
    }
    let disclosure = crate::server_creation::IROH_DISCLOSURE;
    let share = |label: &str, what: &str| {
        Action::new("share", label, Variant::Primary)
            .enabled(!busy)
            .confirm("Let friends join without extra accounts?", &format!("{what} {disclosure}"), "Let friends join", None)
    };
    match (local.iroh, local.tailscale, local.tailscale_app) {
        (false, false, false) => vec![share("Let friends join", RESTARTS)],
        (false, true, _) => vec![share(
            "Let friends join without Tailscale",
            "Friends who use Tailscale stay connected. New invitations need no Tailscale account.",
        )],
        (false, false, true) => vec![share(
            "Let friends join without Tailscale",
            &format!("The server stops using Tailscale. Friends who joined through it need a new invitation from you. {RESTARTS}"),
        )],
        (true, true, _) => vec![Action::new("stop_tailscale", "Stop using Tailscale", Variant::Secondary)
            .enabled(!busy)
            .confirm(
                "Stop using Tailscale?",
                &format!("Friends who joined through Tailscale need a new invitation from you. {RESTARTS}"),
                "Stop using Tailscale",
                None,
            )],
        (true, false, _) => Vec::new(),
    }
}

/// Shares this PC's server without accounts. With `alone`, Tailscale stops.
pub(super) fn share(core: &mut Core, server_id: &str, alone: bool) -> Result<(), ApiError> {
    let server = crate::local_host::server_binary()
        .ok_or_else(|| ApiError::failed("The bundled server is missing. Reinstall Relay to restore it."))?;
    let data = crate::local_host::data_directory().map_err(ApiError::failed)?;
    send(core, server_id, Command::HostIroh { server, data, alone })
}

fn view(bootstrap: &Bootstrap, state: &Hosting, local: Option<&Local>) -> PanelView {
    let mut status = Section::new("relay-hosting", "Hosting status", Some("Whether this community's server is running, and stopping it."));
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        status.blocks.push(Block::Note { text: "Only administrators can see and change hosting.".into() });
        return PanelView { sections: vec![status], ..Default::default() };
    }
    if let Some(error) = &state.error {
        status.blocks.push(Block::Error { text: error.clone() });
    }
    if let Some(notice) = &state.notice {
        status.blocks.push(Block::Success { text: notice.clone() });
    }
    let busy = state.pending.is_some() || state.stopping_local || state.starting_local || state.sharing;
    match (&state.metadata, state.pending) {
        (_, Some((_, Asked::Shutdown))) => status.blocks.push(Block::Status { text: "Stopping the server…".into(), busy: true }),
        _ if state.stopping_local => status.blocks.push(Block::Status { text: "Stopping the server…".into(), busy: true }),
        _ if state.starting_local => status.blocks.push(Block::Status { text: "Starting the server…".into(), busy: true }),
        _ if state.sharing => status.blocks.push(Block::Status { text: "Turning on sharing for friends…".into(), busy: true }),
        _ if state.stopped_local => status.blocks.push(Block::Status { text: "Server is stopped.".into(), busy: false }),
        (Some(_), _) => status.blocks.push(Block::Status { text: "Server is reachable.".into(), busy: false }),
        (None, Some(_)) => status.blocks.push(Block::Status { text: "Checking server…".into(), busy: true }),
        (None, None) => {}
    }
    if let Some(local) = local {
        // A stopped server is reached by nobody; how it is shared comes back with it.
        let text = if state.stopped_local {
            "This server runs on this PC.".into()
        } else {
            format!("This server runs on this PC. {}", sharing_line(local))
        };
        status.blocks.push(Block::Text { text });
        if state.metadata.is_some() && !state.stopped_local {
            status.actions.extend(sharing_actions(local, busy));
        }
    }
    let managed = state.metadata.as_ref().and_then(|metadata| metadata.get("managed_instance")).and_then(Value::as_bool) == Some(true);
    let can_start_local = local.is_some()
        && (state.stopped_local || (state.metadata.is_none() && state.error.is_some()));
    if can_start_local {
        status.actions.push(Action::new("start", "Start server", Variant::Primary).enabled(!busy));
    }
    if managed && !state.stopped_local {
        status.actions.push(
            Action::new("stop", "Stop this server", Variant::Danger)
                .enabled(!busy)
                .confirm("Stop this server?", "Everyone will disconnect until the host starts the server again.", "Stop server", None),
        );
    }
    status.actions.push(Action::new("refresh", "Refresh hosting status", Variant::Secondary).enabled(!busy));
    let mut sections = vec![status];

    let lan_state = local.and_then(|local| local.lan.map(|(choice, actual)| (choice, lan_host::standing(choice, actual, local.tailscale))));
    if let Some((choice, standing)) = lan_state {
        let mut lan = Section::new("relay-hosting-lan", "Find on my local network", None);
        lan.fields.push(Field::Check { id: "lan".into(), label: "Let people on my local network find this community".into(), description: None, value: choice });
        let headline = lan_host::headline(standing).to_owned();
        lan.blocks.push(if standing == Standing::On { Block::Success { text: headline } } else { Block::Text { text: headline } });
        if let Some(error) = &state.lan_error {
            lan.blocks.push(Block::Error { text: error.clone() });
        }
        lan.blocks.push(Block::Note { text: lan_host::WHEN_IT_APPLIES.into() });
        sections.push(lan);
        let mut about = Section::new("relay-hosting-lan-about", "What local network discovery changes", None);
        about.advanced = true;
        about.blocks.push(Block::Text { text: lan_host::WHAT_IT_DOES.into() });
        sections.push(about);
    }

    let server_id = state.metadata.as_ref().and_then(|metadata| metadata.get("server_id")).and_then(Value::as_str);
    if let Some(server_id) = server_id {
        let mut details = Section::new("relay-hosting-details", "Server details", None);
        details.advanced = true;
        details.blocks.push(Block::Text { text: "Server ID".into() });
        details.blocks.push(Block::Code { text: server_id.to_owned(), copy: Some(server_id.to_owned()) });
        sections.push(details);
    }
    PanelView { sections, ..Default::default() }
}

fn chosen(core: &Core, community: Option<&str>) -> Result<(Bootstrap, String), ApiError> {
    let (bootstrap, url) = super::selected(core, community)
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    Ok((bootstrap.clone(), url.to_owned()))
}

fn send(core: &mut Core, server_id: &str, command: Command) -> Result<(), ApiError> {
    core.on_server(server_id, command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })
}

fn admin(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Hosting, asked: Asked) -> Result<(), ApiError> {
    let origin = super::origin_of(bootstrap, url);
    let request_id = core.request_id();
    let (method, path, body) = match asked {
        Asked::Metadata => (AdminMethod::Get, METADATA.to_owned(), Value::Null),
        Asked::Shutdown => {
            let metadata = state.metadata.as_ref().ok_or_else(|| ApiError::field("action", "Refresh hosting status first."))?;
            (
                AdminMethod::Post,
                "/api/admin/shutdown".to_owned(),
                json!({"instance_id": metadata["instance_id"], "confirm_server_id": metadata["server_id"]}),
            )
        }
    };
    send(core, &bootstrap.server_id, Command::Admin { origin, method, path, body, request_id })?;
    state.pending = Some((request_id, asked));
    state.error = None;
    state.notice = None;
    Ok(())
}

fn with_state(
    core: &mut Core,
    community: Option<&str>,
    run: impl FnOnce(&mut Core, &Bootstrap, &str, &mut Hosting) -> Result<(), ApiError>,
) -> Result<PanelView, ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        return Ok(view(&bootstrap, &Hosting::default(), None));
    }
    let key = scope(&bootstrap);
    let mut state = HOSTING.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
    let result = run(core, &bootstrap, &url, &mut state);
    let local = local(&url, &bootstrap.server_id, state.metadata.as_ref());
    let view = view(&bootstrap, &state, local.as_ref());
    HOSTING.with(|all| all.borrow_mut().insert(key, state));
    result.map(|()| view)
}

pub(super) fn get(core: &mut Core, community: Option<&str>, guild_id: Option<&str>) -> Result<PanelView, ApiError> {
    let guild_id = guild_id.map(str::to_owned);
    with_state(core, community, |core, bootstrap, url, state| {
        state.guild_id = guild_id;
        if state.metadata.is_none() && state.pending.is_none() && state.error.is_none() {
            if let Err(error) = admin(core, bootstrap, url, state, Asked::Metadata) {
                state.error = Some(error.message.clone());
            }
        }
        Ok(())
    })
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default().to_owned();
    let value = params.get("value").and_then(Value::as_bool);
    with_state(core, community, |_, _, url, state| {
        let (Some(on), "lan") = (value, field.as_str()) else {
            return Err(ApiError::field("field", "Unknown setting."));
        };
        if !crate::local_host::is_local_url(url) {
            return Err(ApiError::field("lan", "Only a server on this PC can be found on the local network."));
        }
        let data = crate::local_host::data_directory().map_err(|error| ApiError::field("lan", &error))?;
        // Only the saved choice changes; the running server is never restarted.
        state.lan_error = crate::local_host::set_lan_choice(&data, on).err();
        Ok(())
    })
}

pub(super) fn action(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    with_state(core, community, |core, bootstrap, url, state| {
        if state.pending.is_some() || state.stopping_local || state.starting_local || state.sharing {
            return Err(ApiError::field("action", "Wait for the current step."));
        }
        match action.as_str() {
            "refresh" => {
                state.metadata = None;
                state.lan_error = None;
                admin(core, bootstrap, url, state, Asked::Metadata)
            }
            "start" if crate::local_host::is_local_url(url) => {
                let command = match crate::handover_runtime::remembered() {
                    Ok(Some(_)) => Command::RestoreHandoverHost,
                    Err(fault) => {
                        return Err(ApiError::failed(format!(
                            "The saved transferred host could not be opened. {}",
                            fault.message()
                        )));
                    }
                    Ok(None) => {
                        let server = crate::local_host::server_binary().ok_or_else(|| {
                            ApiError::failed(
                                "The bundled server is missing. Reinstall Relay to restore it.",
                            )
                        })?;
                        let data = crate::local_host::data_directory().map_err(ApiError::failed)?;
                        // As it was shared before, so friends' links work again.
                        Command::RestoreLocal { server, data, expected: bootstrap.server_id.clone() }
                    }
                };
                core.send(command).map_err(|refused| {
                    let message = refused
                        .body
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("Relay is busy. Try again.");
                    ApiError::new(ErrorCode::Busy, message)
                })?;
                state.starting_local = true;
                state.stopped_local = false;
                state.error = None;
                state.notice = None;
                Ok(())
            }
            "share" | "stop_tailscale" if crate::local_host::is_local_url(url) => {
                share(core, &bootstrap.server_id, action == "stop_tailscale")?;
                state.sharing = true;
                state.error = None;
                state.notice = None;
                Ok(())
            }
            "stop" if crate::local_host::is_local_url(url) => {
                // The worker checks the running instance's identity and also
                // releases its private connections, as the egui button does.
                send(core, &bootstrap.server_id, Command::StopLocal)?;
                state.stopping_local = true;
                state.error = None;
                state.notice = None;
                Ok(())
            }
            "stop" => admin(core, bootstrap, url, state, Asked::Shutdown),
            _ => Err(ApiError::field("action", "Unknown button.")),
        }
    })
}

fn redraw(core: &mut Core, key: &str) {
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let Some(bootstrap) = core.server(&server_id).cloned() else { return };
    let url = core.server_url(&server_id).unwrap_or_default().to_owned();
    let found = HOSTING.with(|all| {
        all.borrow().get(key).map(|state| (view(&bootstrap, state, local(&url, &server_id, state.metadata.as_ref()).as_ref()), state.guild_id.clone()))
    });
    if let Some((view, guild_id)) = found {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, guild_id.as_deref(), &view)).to_json());
    }
}

fn refresh(core: &mut Core, key: &str) {
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let (Some(bootstrap), Some(url)) = (core.server(&server_id).cloned(), core.server_url(&server_id).map(str::to_owned)) else { return };
    let Some(mut state) = HOSTING.with(|all| all.borrow_mut().remove(key)) else { return };
    let notice = state.notice.take();
    let _ = admin(core, &bootstrap, &url, &mut state, Asked::Metadata);
    state.notice = notice;
    HOSTING.with(|all| all.borrow_mut().insert(key.to_owned(), state));
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let mut resume_target: Option<(String, String)> = None;
    let mut look_again = false;
    let key = HOSTING.with(|all| {
        let mut all = all.borrow_mut();
        let (key, state) = match update {
            Update::AdminResult { request_id, .. } | Update::RequestFailed { request_id, .. } => {
                all.iter_mut().find(|(_, state)| state.pending.is_some_and(|(pending, _)| pending == *request_id))?
            }
            Update::LocalStopped => all.iter_mut().find(|(_, state)| state.stopping_local)?,
            Update::LocalReady { .. } | Update::LocalRestored { .. } => {
                all.iter_mut().find(|(_, state)| state.starting_local)?
            }
            Update::IrohReady { .. } => all.iter_mut().find(|(_, state)| state.sharing)?,
            Update::LocalHostFailed(_) => all.iter_mut().find(|(_, state)| state.starting_local || state.sharing)?,
            // A refused StopLocal or RestoreLocal comes back as a plain error.
            Update::Error(_) => all.iter_mut().find(|(_, state)| state.stopping_local || state.starting_local || state.sharing)?,
            _ => return None,
        };
        match update {
            Update::AdminResult { data, .. } => match state.pending.take()?.1 {
                Asked::Metadata => {
                    state.metadata = Some(data.clone());
                    state.stopped_local = false;
                }
                Asked::Shutdown => state.notice = Some("The server is stopping. Everyone disconnects now.".into()),
            },
            Update::RequestFailed { error, .. } => {
                state.pending = None;
                state.error = Some(error.clone());
            }
            Update::LocalStopped => {
                state.stopping_local = false;
                state.stopped_local = true;
                state.metadata = None;
                state.notice = Some("The server stopped. Choose Start server to start it again.".into());
            }
            Update::IrohReady { .. } => {
                state.sharing = false;
                state.metadata = None;
                state.notice = Some("Friends can join now. Invite them from the server's menu; they need no extra account.".into());
                look_again = true;
            }
            Update::LocalReady { .. } | Update::LocalRestored { .. } => {
                state.starting_local = false;
                state.stopped_local = false;
                state.notice = Some("The server is running again.".into());
                let server_id = key.split('|').next().unwrap_or_default().to_owned();
                if !server_id.is_empty() {
                    resume_target = Some(("http://127.0.0.1:4580".to_owned(), server_id));
                }
            }
            Update::LocalHostFailed(error) => {
                state.stopped_local |= std::mem::take(&mut state.starting_local);
                state.sharing = false;
                state.error = Some(error.clone());
            }
            Update::Error(error) => {
                state.stopped_local |= std::mem::take(&mut state.starting_local);
                state.stopping_local = false;
                state.sharing = false;
                state.error = Some(error.clone());
            }
            _ => {}
        }
        Some(key.clone())
    });
    if let Some((url, server_id)) = resume_target {
        let _ = core.send(Command::Resume {
            url,
            expected_server_id: Some(server_id),
        });
    }
    if let Some(key) = key {
        if look_again {
            // The server may be a new instance, which Stop has to name.
            refresh(core, &key);
        }
        redraw(core, &key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admin_bootstrap() -> Bootstrap {
        let mut bootstrap = Bootstrap::default();
        bootstrap.user.role = "admin".into();
        bootstrap
    }

    fn here() -> Local {
        Local { tailscale: false, tailscale_app: false, iroh: false, can_share: true, lan: None }
    }

    #[test]
    fn a_server_here_can_be_shared_without_accounts_and_then_let_go_of_tailscale() {
        let state = Hosting { metadata: Some(json!({"server_id": "s", "instance_id": "i"})), ..Default::default() };
        let first = |local: Local, state: &Hosting| view(&admin_bootstrap(), state, Some(&local)).sections.remove(0).actions.remove(0);
        let asked = |action: &Action| action.confirm.as_ref().unwrap().body.clone();

        let unshared = first(here(), &state);
        assert_eq!((unshared.id.as_str(), unshared.label.as_str()), ("share", "Let friends join"));
        assert!(asked(&unshared).contains("restarts") && asked(&unshared).contains("public directory"));

        // Relay's own Tailscale stays on next to it: nobody is cut off.
        let next_to = first(Local { tailscale: true, ..here() }, &state);
        assert_eq!(next_to.id, "share");
        assert!(asked(&next_to).contains("stay connected") && !asked(&next_to).contains("restarts"));

        // With the Tailscale app the server moves, so that is said first.
        let app = first(Local { tailscale_app: true, ..here() }, &state);
        assert!(asked(&app).contains("need a new invitation"));

        let both = first(Local { tailscale: true, iroh: true, ..here() }, &state);
        assert_eq!(both.id, "stop_tailscale");
        assert!(asked(&both).contains("need a new invitation"));

        assert_eq!(first(Local { iroh: true, ..here() }, &state).id, "refresh");
        assert_eq!(first(Local { can_share: false, ..here() }, &state).id, "refresh");
        assert!(!first(here(), &Hosting { sharing: true, metadata: state.metadata.clone(), ..Default::default() }).enabled);
    }

    #[test]
    fn stop_is_offered_only_for_a_managed_server_and_asks_first() {
        let mut state = Hosting { metadata: Some(json!({"server_id": "s", "instance_id": "i"})), ..Default::default() };
        let ids = |view: &PanelView| view.sections[0].actions.iter().map(|action| action.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&view(&admin_bootstrap(), &state, None)), ["refresh"]);
        state.metadata = Some(json!({"server_id": "s", "instance_id": "i", "managed_instance": true}));
        let shown = view(&admin_bootstrap(), &state, None);
        assert_eq!(ids(&shown), ["stop", "refresh"]);
        assert!(shown.sections[0].actions[0].confirm.is_some());
        // The server id is there to copy, folded away.
        assert!(shown.sections.iter().any(|section| section.id == "relay-hosting-details" && section.advanced));
    }

    #[test]
    fn a_saved_lan_choice_is_never_shown_as_running() {
        use crate::local_host::LanActual;
        let state = Hosting { metadata: Some(json!({"server_id": "s", "instance_id": "i"})), ..Default::default() };
        let local = Local { iroh: true, lan: Some((true, LanActual::Off)), ..here() };
        let shown = view(&admin_bootstrap(), &state, Some(&local));
        let lan = shown.sections.iter().find(|section| section.id == "relay-hosting-lan").expect("lan section");
        assert!(matches!(&lan.blocks[0], Block::Text { text } if text.starts_with("Saved.")));
        // Another machine's server has no local network switch.
        let remote = view(&admin_bootstrap(), &state, None);
        assert!(remote.sections.iter().all(|section| section.id != "relay-hosting-lan"));
    }

    #[test]
    fn members_see_only_why() {
        let v = view(&Bootstrap::default(), &Hosting::default(), None);
        assert!(v.sections.len() == 1 && v.sections[0].actions.is_empty());
    }

    #[test]
    fn start_is_offered_when_a_local_server_is_stopped_and_never_for_a_remote_server() {
        let local = here();
        let stopped = Hosting { stopped_local: true, ..Default::default() };
        let ids = |v: &PanelView| v.sections[0].actions.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        let local_view = view(&admin_bootstrap(), &stopped, Some(&local));
        assert_eq!(ids(&local_view), ["start", "refresh"]);
        assert!(local_view.sections[0].actions[0].enabled);

        let remote_view = view(&admin_bootstrap(), &stopped, None);
        assert_eq!(ids(&remote_view), ["refresh"]);

        let starting = Hosting { starting_local: true, stopped_local: false, ..Default::default() };
        let busy_view = view(&admin_bootstrap(), &starting, Some(&local));
        assert!(busy_view.sections[0].actions.iter().all(|a| !a.enabled));
    }
}
