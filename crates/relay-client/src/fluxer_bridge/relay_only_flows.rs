//! Rust-driven flows (`flow.open`, `flow.input`, `flow.action`, `flow.close`;
//! topic `flow`). Each flow keeps its state here and sends the page a
//! `FlowView` whenever it changes; the page only draws it.
//!
//! Built: `invite` for a community on another PC (the egui "Invite someone"
//! dialog: one invitation with the device proof, the host pin, this PC's
//! extra addresses and the iroh route, shared as a browser link). The other
//! kinds answer `not_available` until their Rust side lands.

use super::super::{media, Core};
use crate::network::{CommandOrigin, Update};
use crate::relay_web::panel::{Action, Block, FlowView, Variant};
use crate::route_choice::ConnectionPrefs;
use relay_fluxer_bridge::relay_host::dispatch::param_str;
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, ErrorCode, Outgoing};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;

enum Invite {
    Waiting,
    Ready { link: String, local_only: bool },
    Failed(String),
}

struct InviteFlow {
    origin: CommandOrigin,
    host_authority: Option<relay_protocol::handover::RoutePin>,
    request_id: u64,
    state: Invite,
}

enum Flow {
    Invite(InviteFlow),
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
        .register("flow.input", |_, params| {
            let id = param_str(params, "flow_id")?;
            known(id)?;
            Err(ApiError::field("field", "This step has nothing to fill in."))
        })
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

fn open(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let kind = param_str(params, "kind")?;
    let inner = params.get("params").cloned().unwrap_or_else(|| json!({}));
    let flow = match kind {
        "invite" => Flow::Invite(start_invite(core, &inner)?),
        "join" | "host_setup" | "handover" | "relay_account" | "password_reset" => {
            return Err(ApiError::not_available(
                "This is not available in this window yet. Use the classic Relay window for now.",
            ))
        }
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

fn deliver(core: &Core, id: &str, view: Option<FlowView>) {
    core.deliver(&Outgoing::event("flow", json!({ "flow_id": id, "view": view })).to_json());
}

fn redraw(core: &Core, id: &str) {
    let view = FLOWS.with(|flows| flows.borrow().open.get(id).map(view_of));
    if let Some(view) = view {
        deliver(core, id, Some(view));
    }
}

/// Answers from Relay's core for open flows.
pub(super) fn on_update(core: &mut Core, update: &Update) {
    let (request, result) = match update {
        Update::Invite { request_id: Some(request_id), code, proof, .. } => (*request_id, Ok((code.clone(), proof.clone()))),
        Update::InviteFailed { request_id, error, .. } => (*request_id, Err(error.clone())),
        _ => return,
    };
    let changed = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        // One flow kind today; a `let ... else` takes the next ones.
        let (id, Flow::Invite(invite)) = flows.open.iter_mut().find(|(_, flow)| {
            matches!(flow, Flow::Invite(invite) if invite.request_id == request && matches!(invite.state, Invite::Waiting))
        })?;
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

fn start_invite(core: &mut Core, params: &Value) -> Result<InviteFlow, ApiError> {
    let community = super::community_of(core, params);
    let (bootstrap, url) = super::selected(core, community.as_deref())
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    if !bootstrap.has_permission(relay_protocol::PERMISSION_INVITES) {
        return Err(ApiError::not_available("You cannot invite people to this community."));
    }
    if crate::local_host::is_local_url(url) {
        // egui opens the host's sharing setup here instead.
        return Err(ApiError::not_available(
            "This community runs on this PC. Inviting friends to it needs the sharing setup, which is not in this window yet. Use the classic Relay window for now.",
        ));
    }
    let origin = super::origin_of(bootstrap, url);
    let host_authority = bootstrap.host_authority.clone();
    let request_id = core.request_id();
    send(core, crate::network::Command::Invite { origin: origin.clone(), request_id: Some(request_id) })?;
    Ok(InviteFlow { origin, host_authority, request_id, state: Invite::Waiting })
}

/// The same link the egui dialog copies.
fn invitation_link(
    invite: &InviteFlow,
    code: &str,
    proof: Option<crate::invite_proof::InviteProof>,
) -> Result<(String, bool), String> {
    let origin = &invite.origin;
    let pin = crate::host_route::bootstrap_pin(&origin.url, &origin.server_id, invite.host_authority.as_ref(), None)?;
    let offer = media::prefs_get::<ConnectionPrefs>("connection").unwrap_or_default().offer;
    let mut invitation = crate::invitation::Invitation::new(&origin.url, &origin.server_id, code)?.with_authority(pin)?;
    if let Some(proof) = proof {
        invitation = invitation.with_proof(proof);
    }
    let mut invitation = invitation.with_alternatives(&offer)?;
    if let Some(route) = crate::iroh_route::hosted_status(&origin.server_id) {
        invitation = invitation.with_iroh(route.to_invitation()?);
    }
    let local_only = invitation.same_network_only();
    Ok((invitation.for_sharing().browser_link(), local_only))
}

fn view_of(flow: &Flow) -> FlowView {
    match flow {
        Flow::Invite(invite) => invite_view(invite),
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
