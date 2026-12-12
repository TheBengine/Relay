//! Rust-driven flows (`flow.open`, `flow.input`, `flow.action`, `flow.close`;
//! topic `flow`). Each flow keeps its state here and sends the page a
//! `FlowView` whenever it changes; the page only draws it.
//!
//! Built: `invite` for a community on another PC (the egui "Invite someone"
//! dialog: one invitation with the device proof, the host pin, this PC's
//! extra addresses and the iroh route, shared as a browser link). The other
//! kinds answer `not_available` until their Rust side lands. `join` (a
//! friend's invitation, then an account there) is in `relay_only_join.rs`.

use super::super::{media, Core};
use crate::network::{CommandOrigin, Update};
use crate::relay_web::panel::{Action, Block, FlowView, Variant};
use crate::route_choice::ConnectionPrefs;
use relay_fluxer_bridge::relay_host::dispatch::param_str;
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, ErrorCode, Outgoing};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;

#[path = "relay_only_join.rs"]
mod join;
#[path = "relay_only_host_setup.rs"]
mod host;
#[path = "relay_only_handover.rs"]
mod handover;
#[path = "relay_only_relay_account.rs"]
mod relay_account;

enum Invite {
    Waiting,
    Ready { link: String, local_only: bool },
    Failed(String),
}

struct InviteFlow {
    origin: CommandOrigin,
    /// For a server on this PC: the address friends use (its iroh address),
    /// since the origin is 127.0.0.1.
    address: Option<String>,
    host_authority: Option<relay_protocol::handover::RoutePin>,
    request_id: u64,
    state: Invite,
}

enum Flow {
    Invite(InviteFlow),
    Join(Box<join::Join>),
    Host(Box<host::HostSetup>),
    Move(Box<handover::Handover>),
    Account(Box<relay_account::RelayAccount>),
}

#[derive(Default)]
struct Flows {
    next: u64,
    open: HashMap<String, Flow>,
}

thread_local! {
    static FLOWS: RefCell<Flows> = RefCell::new(Flows::default());
}

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("flow.open", open)
        .register("flow.input", flow_input)
        .register("flow.action", action)
        .register("flow.close", |_, params| {
            let id = param_str(params, "flow_id")?;
            FLOWS.with(|flows| flows.borrow_mut().open.remove(id));
            Ok(json!({}))
        });
}

fn known(id: &str) -> Result<(), ApiError> {
    if FLOWS.with(|flows| flows.borrow().open.contains_key(id)) {
        Ok(())
    } else {
        Err(ApiError::new(ErrorCode::Failed, "This dialog has ended. Open it again."))
    }
}

/// `flow.input {flow_id, field, value}`. Fields that change which buttons
/// are on send the page a new view.
fn flow_input(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let id = param_str(params, "flow_id")?.to_owned();
    let field = param_str(params, "field")?;
    let value = params.get("value").cloned().unwrap_or(Value::Null);
    known(&id)?;
    let host = FLOWS.with(|flows| match flows.borrow_mut().open.get_mut(&id) {
        Some(Flow::Join(join)) => join::input(join, field, &value).map(|_| false),
        Some(Flow::Host(host)) => host::input(host, field, &value).map(|_| true),
        Some(Flow::Move(_)) => handover::input(field, &value).map(|_| true),
        Some(Flow::Account(flow)) => relay_account::input(flow, field, &value).map(|_| true),
        _ => Err(ApiError::field("field", "This step has nothing to fill in.")),
    })?;
    // The host choices change the notes under them.
    if field == "invitation" || host {
        redraw(core, &id);
    }
    Ok(json!({}))
}

fn open(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let kind = param_str(params, "kind")?;
    let inner = params.get("params").cloned().unwrap_or_else(|| json!({}));
    let flow = match kind {
        "invite" => {
            let community = super::community_of(core, &inner);
            Flow::Invite(start_invite_for(core, community)?)
        }
        "join" => Flow::Join(Box::new(join::start(&inner))),
        "password_reset" => Flow::Join(Box::new(join::start_saved(core, &inner, true)?)),
        "sign_in" => Flow::Join(Box::new(join::start_saved(core, &inner, false)?)),
        "host_setup" => Flow::Host(Box::new(host::start())),
        "handover" => Flow::Move(Box::new(handover::start(core, &inner)?)),
        "relay_account" => Flow::Account(Box::new(relay_account::start())),
        _ => return Err(ApiError::field("kind", "Unknown dialog.")),
    };
    let view = view_of(&flow);
    let id = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        flows.next += 1;
        let id = format!("flow-{}", flows.next);
        flows.open.insert(id.clone(), flow);
        id
    });
    Ok(json!({ "flow_id": id, "view": view }))
}

fn action(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let id = param_str(params, "flow_id")?.to_owned();
    let action = param_str(params, "action")?;
    known(&id)?;
    // The join flow's buttons. The flow is taken out while it runs, so the
    // core can be used freely, and put back unless it closed.
    let taken = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        match flows.open.remove(&id) {
            Some(Flow::Join(join)) => Some(join),
            Some(other) => {
                flows.open.insert(id.clone(), other);
                None
            }
            None => None,
        }
    });
    let account = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        match flows.open.remove(&id) {
            Some(Flow::Account(flow)) => Some(flow),
            Some(other) => {
                flows.open.insert(id.clone(), other);
                None
            }
            None => None,
        }
    });
    if let Some(mut flow) = account {
        let result = relay_account::action(core, &mut flow, action);
        let next = match &result {
            Ok(relay_account::Outcome::Close) => None,
            Ok(relay_account::Outcome::Join) => Some(Flow::Join(Box::new(join::start(&json!({}))))),
            Ok(relay_account::Outcome::Stay) | Err(_) => Some(Flow::Account(flow)),
        };
        match next {
            Some(next) => {
                FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), next));
                redraw(core, &id);
            }
            None => deliver(core, &id, None),
        }
        return result.map(|_| json!({}));
    }
    let moving = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        match flows.open.remove(&id) {
            Some(Flow::Move(flow)) => Some(flow),
            Some(other) => {
                flows.open.insert(id.clone(), other);
                None
            }
            None => None,
        }
    });
    if let Some(mut flow) = moving {
        let result = handover::action(core, &mut flow, action);
        if matches!(result, Ok(true)) {
            deliver(core, &id, None);
        } else {
            FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), Flow::Move(flow)));
            redraw(core, &id);
        }
        return result.map(|_| json!({}));
    }
    let host = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        match flows.open.remove(&id) {
            Some(Flow::Host(host)) => Some(host),
            Some(other) => {
                flows.open.insert(id.clone(), other);
                None
            }
            None => None,
        }
    });
    if let Some(mut flow) = host {
        let outcome = host::action(core, &mut flow, action);
        match &outcome {
            Ok(host::Outcome::Close) => deliver(core, &id, None),
            Ok(host::Outcome::Invite(server_id)) => match start_invite_for(core, Some(server_id.clone())) {
                Ok(invite) => {
                    FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), Flow::Invite(invite)));
                    redraw(core, &id);
                }
                Err(error) => {
                    FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), Flow::Host(flow)));
                    return Err(error);
                }
            },
            Ok(host::Outcome::Stay) | Err(_) => {
                FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), Flow::Host(flow)));
                redraw(core, &id);
            }
        }
        return outcome.map(|_| json!({}));
    }
    if let Some(mut flow) = taken {
        let result = join::action(core, &mut flow, action);
        let close = matches!(result, Ok(true));
        if close {
            deliver(core, &id, None);
        } else {
            FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), Flow::Join(flow)));
            redraw(core, &id);
        }
        return result.map(|_| json!({}));
    }
    match action {
        "done" => {
            FLOWS.with(|flows| flows.borrow_mut().open.remove(&id));
            deliver(core, &id, None);
        }
        "again" => {
            let request_id = core.request_id();
            let command = FLOWS.with(|flows| {
                let mut flows = flows.borrow_mut();
                let Some(Flow::Invite(invite)) = flows.open.get_mut(&id) else {
                    return None;
                };
                invite.request_id = request_id;
                invite.state = Invite::Waiting;
                Some(crate::network::Command::Invite { origin: invite.origin.clone(), request_id: Some(request_id) })
            });
            if let Some(command) = command {
                send(core, command)?;
            }
            redraw(core, &id);
        }
        _ => return Err(ApiError::field("action", "Unknown button.")),
    }
    Ok(json!({}))
}

fn send(core: &Core, command: crate::network::Command) -> Result<(), ApiError> {
    core.send(command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })
}

/// A Relay-account sign-in that finished closes its dialog with the login
/// the page signs in with.
fn finish_account_flows(core: &mut Core, update: &Update) {
    let done: Vec<(String, Value)> = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        let finished: Vec<(String, Value)> = flows
            .open
            .iter_mut()
            .filter_map(|(id, flow)| match flow {
                Flow::Account(flow) => relay_account::on_update(flow, update).map(|done| (id.clone(), done)),
                _ => None,
            })
            .collect();
        for (id, _) in &finished {
            flows.open.remove(id);
        }
        finished
    });
    for (id, result) in done {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("flow", json!({ "flow_id": id, "view": Value::Null, "done": result })).to_json());
    }
}

fn deliver(core: &Core, id: &str, view: Option<FlowView>) {
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("flow", json!({ "flow_id": id, "view": view })).to_json());
}

fn redraw(core: &Core, id: &str) {
    let view = FLOWS.with(|flows| flows.borrow().open.get(id).map(view_of));
    if let Some(view) = view {
        deliver(core, id, Some(view));
    }
}

/// Runs `each` on every open join and host flow, with the flow taken out so
/// it may use the core; redraws changed ones and ends closed ones.
fn each_flow(core: &mut Core, mut each: impl FnMut(&mut Core, &mut Flow) -> (bool, bool)) {
    let ids: Vec<String> = FLOWS.with(|flows| {
        flows
            .borrow()
            .open
            .iter()
            .filter(|(_, f)| !matches!(f, Flow::Invite(_)))
            .map(|(id, _)| id.clone())
            .collect()
    });
    for id in ids {
        let Some(mut flow) = FLOWS.with(|flows| flows.borrow_mut().open.remove(&id)) else {
            continue;
        };
        let (changed, close) = each(core, &mut flow);
        if close {
            deliver(core, &id, None);
            continue;
        }
        FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), flow));
        if changed {
            redraw(core, &id);
        }
    }
}

/// Every pass of the bridge loop: route measuring of open join flows.
pub(super) fn tick(core: &mut Core) {
    each_flow(core, |core, flow| match flow {
        Flow::Join(join) => (join::tick(core, join), false),
        Flow::Host(host) => (host::tick(core, host), false),
        Flow::Account(flow) => (relay_account::tick(flow), false),
        Flow::Invite(_) | Flow::Move(_) => (false, false),
    });
}

/// Answers from Relay's core for open flows.
pub(super) fn on_update(core: &mut Core, update: &Update) {
    each_flow(core, |core, flow| match flow {
        Flow::Join(join) => join::on_update(core, join, update),
        Flow::Host(host) => host::on_update(core, host, update),
        Flow::Move(flow) => (handover::on_update(core, flow, update), false),
        Flow::Account(_) | Flow::Invite(_) => (false, false),
    });
    finish_account_flows(core, update);
    let (request, result) = match update {
        Update::Invite { request_id: Some(request_id), code, proof, .. } => (*request_id, Ok((code.clone(), proof.clone()))),
        Update::InviteFailed { request_id, error, .. } => (*request_id, Err(error.clone())),
        _ => return,
    };
    let changed = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        let (id, flow) = flows.open.iter_mut().find(|(_, flow)| {
            matches!(flow, Flow::Invite(invite) if invite.request_id == request && matches!(invite.state, Invite::Waiting))
        })?;
        let Flow::Invite(invite) = flow else { return None };
        invite.state = match result {
            Ok((code, proof)) => match invitation_link(invite, &code, proof) {
                Ok((link, local_only)) => Invite::Ready { link, local_only },
                Err(error) => Invite::Failed(error),
            },
            Err(error) => Invite::Failed(error),
        };
        Some(id.clone())
    });
    if let Some(id) = changed {
        redraw(core, &id);
    }
}

// ---- invite ----------------------------------------------------------------------

fn start_invite_for(core: &mut Core, community: Option<String>) -> Result<InviteFlow, ApiError> {
    let (bootstrap, url) = super::selected(core, community.as_deref())
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    if !bootstrap.has_permission(relay_protocol::PERMISSION_INVITES) {
        return Err(ApiError::not_available("You cannot invite people to this community."));
    }
    // A server on this PC is invited to by the way it is shared (egui
    // `invitation_draft`): without accounts (iroh) works here; Tailscale
    // sharing needs its access link, which the classic window makes.
    let address = if crate::local_host::is_local_url(url) {
        if crate::local_host::shared_address(&bootstrap.server_id).is_some() {
            return Err(ApiError::not_available(
                "This server is shared through Tailscale. Inviting to it needs the Tailscale access link, which is in the classic Relay window for now.",
            ));
        }
        let route = crate::iroh_route::hosted_status(&bootstrap.server_id).ok_or_else(|| {
            ApiError::not_available(
                "Friends cannot reach this server yet. Turn on sharing without extra accounts first: create the server in this window, or use the classic Relay window.",
            )
        })?;
        Some(route.address())
    } else {
        None
    };
    let origin = super::origin_of(bootstrap, url);
    let host_authority = bootstrap.host_authority.clone();
    let request_id = core.request_id();
    send(core, crate::network::Command::Invite { origin: origin.clone(), request_id: Some(request_id) })?;
    Ok(InviteFlow { origin, address, host_authority, request_id, state: Invite::Waiting })
}

/// The same link the egui dialog copies.
fn invitation_link(
    invite: &InviteFlow,
    code: &str,
    proof: Option<crate::invite_proof::InviteProof>,
) -> Result<(String, bool), String> {
    let origin = &invite.origin;
    let pin = crate::host_route::bootstrap_pin(&origin.url, &origin.server_id, invite.host_authority.as_ref(), None)?;
    let server = invite.address.as_deref().unwrap_or(&origin.url);
    let mut invitation = crate::invitation::Invitation::new(server, &origin.server_id, code)?.with_authority(pin)?;
    if let Some(proof) = proof {
        invitation = invitation.with_proof(proof);
    }
    // This PC's extra addresses belong to remote servers' invitations only;
    // a server on this PC is reached by its own sharing route.
    if invite.address.is_none() {
        let offer = media::prefs_get::<ConnectionPrefs>("connection").unwrap_or_default().offer;
        invitation = invitation.with_alternatives(&offer)?;
    }
    if let Some(route) = crate::iroh_route::hosted_status(&origin.server_id) {
        invitation = invitation.with_iroh(route.to_invitation()?);
    }
    let local_only = invitation.same_network_only();
    Ok((invitation.for_sharing().browser_link(), local_only))
}

fn view_of(flow: &Flow) -> FlowView {
    match flow {
        Flow::Invite(invite) => invite_view(invite),
        Flow::Join(join) => join::view(join),
        Flow::Host(host) => host::view(host),
        Flow::Move(flow) => handover::view(flow),
        Flow::Account(flow) => relay_account::view(flow),
    }
}

fn invite_view(invite: &InviteFlow) -> FlowView {
    let mut view = FlowView { title: "Invite someone".into(), ..Default::default() };
    match &invite.state {
        Invite::Waiting => view.blocks.push(Block::Status { text: "Creating an invitation…".into(), busy: true }),
        Invite::Ready { link, local_only } => {
            view.blocks.push(Block::Text {
                text: "Send this link to a friend in any chat. Opening it brings them straight into Relay.".into(),
            });
            if *local_only {
                view.blocks.push(Block::Warning {
                    title: "Works only on your network".into(),
                    text: "Friends must be on the same Wi-Fi or VPN. For friends in other homes, turn on internet sharing on the PC that hosts this server.".into(),
                });
            }
            view.blocks.push(Block::Code { text: link.clone(), copy: Some(link.clone()) });
            view.actions.push(Action::new("done", "Done", Variant::Primary));
        }
        Invite::Failed(error) => {
            view.blocks.push(Block::Error { text: error.clone() });
            view.actions.push(Action::new("again", "Try again", Variant::Primary));
        }
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(state: Invite) -> InviteFlow {
        InviteFlow {
            origin: CommandOrigin { url: "https://relay.example".into(), server_id: "759d7267-21d3-43f0-a557-f294f6a2bb6b".into(), user_id: "u1".into() },
            address: None,
            host_authority: None,
            request_id: 7,
            state,
        }
    }

    #[test]
    fn invite_views_follow_the_egui_dialog() {
        let waiting = invite_view(&flow(Invite::Waiting));
        assert!(matches!(waiting.blocks[..], [Block::Status { busy: true, .. }]) && waiting.actions.is_empty());

        let ready = invite_view(&flow(Invite::Ready { link: "https://relay.example/join#x".into(), local_only: true }));
        assert!(ready.blocks.iter().any(|b| matches!(b, Block::Warning { title, .. } if title == "Works only on your network")));
        assert!(ready.blocks.iter().any(|b| matches!(b, Block::Code { copy: Some(c), .. } if c.ends_with("#x"))));
        assert_eq!(ready.actions.len(), 1);

        let failed = invite_view(&flow(Invite::Failed("No permission".into())));
        assert!(matches!(&failed.blocks[..], [Block::Error { text }] if text == "No permission"));
    }

    #[test]
    fn the_link_carries_the_code_and_server() {
        let (link, local_only) = invitation_link(&flow(Invite::Waiting), "abc123", None).unwrap();
        assert!(!local_only);
        let parsed = crate::invitation::Invitation::parse(&link).unwrap();
        assert_eq!((parsed.server_id.as_str(), parsed.code.as_str()), ("759d7267-21d3-43f0-a557-f294f6a2bb6b", "abc123"));
    }
}
