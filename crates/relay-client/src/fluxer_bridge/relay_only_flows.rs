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
use crate::relay_web::panel::{Action, Block, Field, FlowView, Variant};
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
#[path = "relay_only_keep_place.rs"]
pub(super) mod keep_place;

enum Invite {
    /// A Tailscale-shared server on this PC needs the friend's Tailscale share
    /// link (or confirmation that the friend already has access) first.
    NeedTailscaleAccess {
        share_url: String,
        existing_access: bool,
        error: Option<String>,
        /// This server can also be shared without accounts, right away.
        can_skip: bool,
    },
    /// A server on this PC that only this PC can reach.
    NotShared { error: Option<String> },
    /// Sharing without accounts (iroh) is being turned on.
    Sharing,
    Waiting,
    Ready { link: String, local_only: bool },
    Failed(String),
}

struct InviteFlow {
    origin: CommandOrigin,
    /// For a server on this PC: the address friends use (its iroh or Tailscale
    /// address), since the origin is 127.0.0.1.
    address: Option<String>,
    /// Optional Tailscale share link to carry inside the invitation.
    network_share: Option<String>,
    host_authority: Option<relay_protocol::handover::RoutePin>,
    request_id: u64,
    state: Invite,
    /// "Copy invitation to this channel": the channel the link opens, as
    /// (Relay channel id, name).
    channel: Option<(String, String)>,
    /// Optional login/open payload carried over from `host_setup` so closing
    /// the post-setup invite modal still enters the new server from the start page.
    after_done: Option<Value>,
}

enum Flow {
    Invite(InviteFlow),
    Join(Box<join::Join>),
    Host(Box<host::HostSetup>),
    Move(Box<handover::Handover>),
    Account(Box<relay_account::RelayAccount>),
    Keep(Box<keep_place::KeepPlace>),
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
        Some(Flow::Invite(invite)) => {
            let Invite::NeedTailscaleAccess {
                share_url,
                existing_access,
                error,
                ..
            } = &mut invite.state
            else {
                return Err(ApiError::field("field", "This step has nothing to fill in."));
            };
            match field {
                "share_url" => {
                    *share_url = value
                        .as_str()
                        .ok_or_else(|| ApiError::field(field, "Expected text."))?
                        .to_owned();
                    *error = None;
                    Ok(true)
                }
                "existing_access" => {
                    *existing_access = value
                        .as_bool()
                        .ok_or_else(|| ApiError::field(field, "Expected on or off."))?;
                    *error = None;
                    Ok(true)
                }
                _ => Err(ApiError::field("field", "This step has no such field.")),
            }
        }
        Some(Flow::Join(join)) => join::input(join, field, &value).map(|_| false),
        Some(Flow::Host(host)) => host::input(host, field, &value).map(|_| true),
        Some(Flow::Move(_)) => handover::input(field, &value).map(|_| true),
        Some(Flow::Account(flow)) => relay_account::input(flow, field, &value).map(|_| true),
        Some(Flow::Keep(flow)) => keep_place::input(flow, field, &value).map(|_| false),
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
            let channel = channel_of(core, &inner);
            Flow::Invite(start_invite_for(core, community, channel)?)
        }
        "join" => Flow::Join(Box::new(join::with_known_name(core, join::start(&inner)))),
        "password_reset" => Flow::Join(Box::new(join::start_saved(core, &inner, true)?)),
        "sign_in" => Flow::Join(Box::new(join::start_saved(core, &inner, false)?)),
        "host_setup" => Flow::Host(Box::new(host::start())),
        "handover" => Flow::Move(Box::new(handover::start(core, &inner)?)),
        "relay_account" => Flow::Account(Box::new(relay_account::start())),
        "keep_place" => Flow::Keep(Box::new(keep_place::start(core, &inner)?)),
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
            Ok(relay_account::Outcome::Done(done)) => {
                deliver_done(core, &id, done.clone());
                return Ok(json!({}));
            }
            Ok(relay_account::Outcome::Close) => None,
            Ok(relay_account::Outcome::Join) => Some(Flow::Join(Box::new(join::with_known_name(core, join::start(&json!({})))))),
            Ok(relay_account::Outcome::Host) => Some(Flow::Host(Box::new(host::start()))),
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
    let keeping = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        match flows.open.remove(&id) {
            Some(Flow::Keep(flow)) => Some(flow),
            Some(other) => {
                flows.open.insert(id.clone(), other);
                None
            }
            None => None,
        }
    });
    if let Some(mut flow) = keeping {
        let result = keep_place::action(core, &mut flow, action);
        if matches!(result, Ok(true)) {
            deliver(core, &id, None);
        } else {
            FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), Flow::Keep(flow)));
            redraw(core, &id);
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
            Ok(host::Outcome::Close) => match flow.done_info.take() {
                Some(done) => deliver_done(core, &id, done),
                None => deliver(core, &id, None),
            },
            Ok(host::Outcome::Invite(server_id)) => match start_invite_for(core, Some(server_id.clone()), None) {
                Ok(mut invite) => {
                    invite.after_done = flow.done_info.take();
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
            match landing_of(&mut Flow::Join(flow)) {
                Some(done) => deliver_done(core, &id, done),
                None => deliver(core, &id, None),
            }
        } else {
            FLOWS.with(|flows| flows.borrow_mut().open.insert(id.clone(), Flow::Join(flow)));
            redraw(core, &id);
        }
        return result.map(|_| json!({}));
    }
    match action {
        "done" => {
            let after_done = FLOWS.with(|flows| match flows.borrow_mut().open.remove(&id) {
                Some(Flow::Invite(mut invite)) => invite.after_done.take(),
                _ => None,
            });
            match after_done {
                Some(done) => deliver_done(core, &id, done),
                None => deliver(core, &id, None),
            }
        }
        "open_tailscale_sharing" => {
            let page = FLOWS.with(|flows| {
                let flows = flows.borrow();
                let Some(Flow::Invite(invite)) = flows.open.get(&id) else {
                    return None;
                };
                invite
                    .address
                    .as_deref()
                    .and_then(crate::tailscale_connect::sharing_page_url)
            });
            if let Some(page) = page {
                core.open_in_browser(&page);
            }
        }
        "create_invite" => {
            let request_id = core.request_id();
            let command = FLOWS.with(|flows| -> Result<Option<crate::network::Command>, ApiError> {
                let mut flows = flows.borrow_mut();
                let Some(Flow::Invite(invite)) = flows.open.get_mut(&id) else {
                    return Ok(None);
                };
                let Invite::NeedTailscaleAccess {
                    share_url,
                    existing_access,
                    error,
                    ..
                } = &mut invite.state
                else {
                    return Err(ApiError::field("action", "This button is not part of this step."));
                };
                let trimmed = share_url.trim().to_owned();
                if !*existing_access && !crate::invitation::valid_share_url(&trimmed) {
                    *error = Some(
                        "Choose Share → Copy invite link → Copy share link, then paste the link here.".into(),
                    );
                    return Ok(None);
                }
                invite.network_share = (!*existing_access).then_some(trimmed);
                invite.request_id = request_id;
                invite.state = Invite::Waiting;
                Ok(Some(crate::network::Command::Invite {
                    origin: invite.origin.clone(),
                    request_id: Some(request_id),
                }))
            })?;
            if let Some(command) = command {
                send(core, command)?;
            }
            redraw(core, &id);
        }
        "share_now" => {
            let server_id = FLOWS.with(|flows| match flows.borrow().open.get(&id) {
                Some(Flow::Invite(InviteFlow {
                    origin,
                    state: Invite::NotShared { .. } | Invite::NeedTailscaleAccess { can_skip: true, .. },
                    ..
                })) => Some(origin.server_id.clone()),
                _ => None,
            });
            let server_id = server_id.ok_or_else(|| ApiError::field("action", "This button is not part of this step."))?;
            super::hosting::share(core, &server_id, false)?;
            FLOWS.with(|flows| {
                if let Some(Flow::Invite(invite)) = flows.borrow_mut().open.get_mut(&id) {
                    invite.state = Invite::Sharing;
                }
            });
            redraw(core, &id);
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

/// A join that ended in a community tells the page where to go.
fn landing_of(flow: &mut Flow) -> Option<Value> {
    match flow {
        Flow::Join(join) => join.landing.take(),
        _ => None,
    }
}

fn deliver_done(core: &Core, id: &str, done: Value) {
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("flow", json!({ "flow_id": id, "view": Value::Null, "done": done })).to_json());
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
            match landing_of(&mut flow) {
                Some(done) => deliver_done(core, &id, done),
                None => deliver(core, &id, None),
            }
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
        Flow::Account(flow) => (relay_account::tick(core, flow), false),
        Flow::Move(flow) => (handover::tick(core, flow), false),
        Flow::Invite(_) | Flow::Keep(_) => (false, false),
    });
}

/// Answers from Relay's core for open flows.
pub(super) fn on_update(core: &mut Core, update: &Update) {
    each_flow(core, |core, flow| match flow {
        Flow::Join(join) => join::on_update(core, join, update),
        Flow::Host(host) => host::on_update(core, host, update),
        Flow::Move(flow) => (handover::on_update(core, flow, update), false),
        Flow::Keep(flow) => keep_place::on_update(flow, update),
        Flow::Account(_) | Flow::Invite(_) => (false, false),
    });
    finish_account_flows(core, update);
    finish_sharing(core, update);
    if matches!(update, Update::GuestKept { .. }) {
        // The communities list drops the Guest label.
        super::push(core, "connection");
    }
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

/// Sharing was turned on from an invite dialog: it goes on to the invitation,
/// or shows why friends still cannot join.
fn finish_sharing(core: &mut Core, update: &Update) {
    let waiting = FLOWS.with(|flows| {
        flows.borrow().open.iter()
            .find(|(_, flow)| matches!(flow, Flow::Invite(invite) if matches!(invite.state, Invite::Sharing)))
            .map(|(id, _)| id.clone())
    });
    let Some(id) = waiting else { return };
    let request_id = core.request_id();
    let command = FLOWS.with(|flows| {
        let mut flows = flows.borrow_mut();
        let Some(Flow::Invite(invite)) = flows.open.get_mut(&id) else { return None };
        match update {
            Update::IrohReady { route, .. } => {
                invite.address = Some(route.address());
                invite.request_id = request_id;
                invite.state = Invite::Waiting;
                Some(Some(crate::network::Command::Invite { origin: invite.origin.clone(), request_id: Some(request_id) }))
            }
            Update::LocalHostFailed(error) | Update::Error(error) => {
                invite.state = Invite::NotShared { error: Some(error.clone()) };
                Some(None)
            }
            _ => None,
        }
    });
    let Some(command) = command else { return };
    if let Some(Err(refused)) = command.map(|command| send(core, command)) {
        FLOWS.with(|flows| {
            if let Some(Flow::Invite(invite)) = flows.borrow_mut().open.get_mut(&id) {
                invite.state = Invite::Failed(refused.message.clone());
            }
        });
    }
    redraw(core, &id);
}

/// The Relay channel behind a `channel_id` parameter, as (server id,
/// channel id). The channel menu's "Copy invitation to this channel" sends it.
fn channel_of(core: &mut Core, params: &Value) -> Option<(String, String)> {
    let snowflake = match params.get("channel_id")? {
        Value::String(text) => text.parse::<u64>().ok()?,
        Value::Number(number) => number.as_u64()?,
        _ => return None,
    };
    match core.ids().relay_id(snowflake)? {
        (relay_fluxer_bridge::ids::Kind::Channel, key) => {
            let (server, channel) = key.split_once('/')?;
            Some((server.to_owned(), channel.to_owned()))
        }
        _ => None,
    }
}

fn start_invite_for(
    core: &mut Core,
    community: Option<String>,
    channel: Option<(String, String)>,
) -> Result<InviteFlow, ApiError> {
    // A channel names its community, even when the page sent no guild id.
    let community = community.or_else(|| channel.as_ref().map(|(server, _)| server.clone()));
    let (bootstrap, url) = super::selected(core, community.as_deref())
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    if !bootstrap.has_permission(relay_protocol::PERMISSION_INVITES) {
        return Err(ApiError::not_available("You cannot invite people to this community."));
    }
    // A server on this PC is invited to by the way it is shared: without
    // accounts (iroh) creates the link directly; Tailscale asks for the
    // friend's Tailscale share link first.
    let server_id = bootstrap.server_id.clone();
    let can_share = crate::iroh_route::available();
    let mut not_shared = false;
    let (address, needs_tailscale_access) = if crate::local_host::is_local_url(url) {
        if let Some(route) = crate::iroh_route::hosted_status(&bootstrap.server_id) {
            (Some(route.address()), false)
        } else if let Some(ts_addr) = crate::local_host::shared_address(&bootstrap.server_id) {
            (Some(ts_addr), true)
        } else if can_share {
            not_shared = true;
            (None, false)
        } else {
            return Err(ApiError::not_available(super::super::guild_admin::NOT_SHARED_YET));
        }
    } else {
        (None, false)
    };
    let channel = match channel {
        Some((server, channel)) if server == bootstrap.server_id => {
            let found = bootstrap.channels.iter().find(|c| c.id == channel);
            let found = found.ok_or_else(|| ApiError::field("channel_id", "This channel is not in the community any more."))?;
            Some((found.id.clone(), found.name.clone()))
        }
        Some(_) => return Err(ApiError::field("channel_id", "This channel belongs to another community.")),
        None => None,
    };
    let origin = super::origin_of(bootstrap, url);
    let host_authority = bootstrap.host_authority.clone();
    if not_shared {
        let state = Invite::NotShared { error: None };
        return Ok(InviteFlow { origin, address, network_share: None, host_authority, request_id: 0, state, channel, after_done: None });
    }
    if needs_tailscale_access {
        // Only next to Relay's own Tailscale address: with the Tailscale app
        // the server would leave it, which is a choice for the Hosting page.
        let can_skip = can_share && crate::embedded_network::hosted_status(&server_id).is_some();
        return Ok(InviteFlow {
            origin,
            address,
            network_share: None,
            host_authority,
            request_id: 0,
            state: Invite::NeedTailscaleAccess {
                share_url: String::new(),
                existing_access: false,
                error: None,
                can_skip,
            },
            channel,
            after_done: None,
        });
    }
    let request_id = core.request_id();
    send(core, crate::network::Command::Invite { origin: origin.clone(), request_id: Some(request_id) })?;
    Ok(InviteFlow { origin, address, network_share: None, host_authority, request_id, state: Invite::Waiting, channel, after_done: None })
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
    invitation = invitation.with_channel(invite.channel.as_ref().map(|(id, _)| id.as_str()))?;
    // This PC's extra addresses belong to remote servers' invitations only;
    // a server on this PC is reached by its own sharing route.
    if invite.address.is_none() {
        let offer = media::prefs_get::<ConnectionPrefs>("connection").unwrap_or_default().offer;
        invitation = invitation.with_alternatives(&offer)?;
    }
    if let Some(share) = &invite.network_share {
        invitation = invitation.with_network_share(share)?;
    }
    if let Some(route) = crate::iroh_route::for_invitation(&origin.server_id, server)? {
        invitation = invitation.with_iroh(route);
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
        Flow::Keep(flow) => keep_place::view(flow),
    }
}

fn invite_view(invite: &InviteFlow) -> FlowView {
    let title = match &invite.channel {
        Some((_, name)) => format!("Invite someone to #{name}"),
        None => "Invite someone".into(),
    };
    let mut view = FlowView { title, ..Default::default() };
    match &invite.state {
        Invite::NeedTailscaleAccess {
            share_url,
            existing_access,
            error,
            can_skip,
        } => {
            if *can_skip {
                view.blocks.push(Block::Note { text: "This server is shared through Tailscale. You can also invite friends without it: they need no extra account, and friends who use Tailscale stay connected.".into() });
                view.blocks.push(Block::Note { text: crate::server_creation::IROH_DISCLOSURE.into() });
                view.actions.push(Action::new("share_now", "Invite without Tailscale", Variant::Primary));
            }
            view.blocks.push(Block::Text {
                text: "Open the Tailscale sharing page, choose Relay, then the ••• menu, then Share → Copy invite link → Copy share link, then paste the link here.".into(),
            });
            if let Some(addr) = &invite.address {
                view.blocks.push(Block::Note {
                    text: format!(
                        "Can't find Relay? Choose Relay at {}.",
                        addr.trim_start_matches("http://").trim_end_matches(":4580")
                    ),
                });
            }
            if !*existing_access {
                let invalid = !share_url.trim().is_empty()
                    && !crate::invitation::valid_share_url(share_url.trim());
                view.fields.push(Field::Text {
                    id: "share_url".into(),
                    label: "Access link from the sharing page".into(),
                    value: share_url.clone(),
                    placeholder: Some("https://login.tailscale.com/admin/invite/…".into()),
                    max: Some(1024),
                    error: invalid.then(|| {
                        "Choose Share → Copy invite link → Copy share link, then paste the link here.".into()
                    }),
                });
            }
            view.fields.push(Field::check(
                "existing_access",
                "This friend already has access",
                "Skip the Tailscale share link if you already shared this PC with them in Tailscale.",
                *existing_access,
            ));
            if let Some(error) = error {
                view.blocks.push(Block::Error { text: error.clone() });
            }
            if !*existing_access
                && invite
                    .address
                    .as_deref()
                    .and_then(crate::tailscale_connect::sharing_page_url)
                    .is_some()
            {
                view.actions.push(Action::new(
                    "open_tailscale_sharing",
                    "Give access to a friend",
                    Variant::Secondary,
                ));
            }
            let ready = *existing_access || crate::invitation::valid_share_url(share_url.trim());
            view.actions.push(
                Action::new("create_invite", "Create invitation", Variant::Primary).enabled(ready),
            );
        }
        Invite::NotShared { error } => {
            if let Some(error) = error {
                view.blocks.push(Block::Error { text: error.clone() });
            }
            view.blocks.push(Block::Text { text: "Only this PC can reach this server. Let friends join, and Relay makes the invitation right after. They need no extra account.".into() });
            view.blocks.push(Block::Note { text: super::hosting::RESTARTS.into() });
            view.blocks.push(Block::Note { text: crate::server_creation::IROH_DISCLOSURE.into() });
            view.actions.push(Action::new("share_now", "Let friends join", Variant::Primary));
        }
        Invite::Sharing => view.blocks.push(Block::Status { text: "Turning on sharing for friends…".into(), busy: true }),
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
            if invite.channel.is_some() {
                view.blocks.push(Block::Note {
                    text: "The link opens this channel when they join. A voice channel is only shown; they join the call themselves.".into(),
                });
            }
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
            network_share: None,
            host_authority: None,
            request_id: 7,
            state,
            channel: None,
            after_done: None,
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

    #[test]
    fn an_invitation_to_a_joined_server_carries_the_way_to_it() {
        let saved = crate::iroh_route::SavedIroh {
            endpoint_id: "c7".repeat(32),
            relay: None,
            token: "t".repeat(43),
        };
        let mut joined = flow(Invite::Waiting);
        joined.origin.url = saved.address();
        // Without the way it would be useless, so the inviter is told instead.
        assert!(invitation_link(&joined, "abc123", None).unwrap_err().contains("would not work"));
        crate::iroh_route::register(&saved);
        let (link, local_only) = invitation_link(&joined, "abc123", None).unwrap();
        assert!(!local_only);
        let route = crate::invitation::Invitation::parse(&link).unwrap().iroh.unwrap();
        assert_eq!(crate::iroh_route::SavedIroh::from_invitation(&route), saved);
    }

    #[test]
    fn tailscale_invite_asks_for_share_link_and_never_mentions_classic() {
        let mut f = flow(Invite::NeedTailscaleAccess {
            share_url: String::new(),
            existing_access: false,
            error: None,
            can_skip: false,
        });
        f.address = Some("http://100.70.1.2:4580".into());
        let v = invite_view(&f);
        assert!(v.actions.iter().any(|a| a.id == "open_tailscale_sharing"));
        assert!(v.actions.iter().any(|a| a.id == "create_invite" && !a.enabled));
        assert!(!serde_json::to_string(&v).unwrap().to_lowercase().contains("classic"));

        f.state = Invite::NeedTailscaleAccess {
            share_url: String::new(),
            existing_access: true,
            error: None,
            can_skip: true,
        };
        let v = invite_view(&f);
        assert!(v.actions.iter().any(|a| a.id == "create_invite" && a.enabled));
        assert!(v.actions.iter().any(|a| a.id == "share_now"));
    }

    #[test]
    fn a_server_only_this_pc_reaches_offers_to_let_friends_join() {
        let v = invite_view(&flow(Invite::NotShared { error: Some("Leave the call first.".into()) }));
        assert!(matches!(&v.blocks[0], Block::Error { text } if text == "Leave the call first."));
        assert!(v.blocks.iter().any(|b| matches!(b, Block::Note { text } if text.contains("public directory"))));
        assert_eq!(v.actions.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["share_now"]);
        assert!(invite_view(&flow(Invite::Sharing)).actions.is_empty());
    }
}
