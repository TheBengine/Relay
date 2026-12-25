//! Server administration: the wiring of `relay_fluxer_bridge::guild_admin`.
//!
//! The pure layer turns a Fluxer request into a `Plan`; this file carries the
//! plan out with Relay's core and turns the answers back. Contract:
//! `docs/fluxer-ui/server-admin-mapping.md` §12.
//!
//! Relay invitation links stay in this file's memory. The page only sees
//! `rlh_` handles; copying a link goes through `guild_admin.copyInvite`,
//! which writes the clipboard from Rust.

use super::{Area, Core, Outcome};
use crate::network::{AdminMethod, Command, CommandOrigin, Update};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::guild_admin::caps::Capabilities;
use relay_fluxer_bridge::guild_admin::invites::{Handles, Origin};
use relay_fluxer_bridge::guild_admin::plan::{Fetch, Method, Mode, Plan, RelayCall, Reply};
use relay_fluxer_bridge::guild_admin::view::{AdminMember, Category, CommunityView};
use relay_fluxer_bridge::guild_admin::{events, model, plan, routes};
use relay_fluxer_bridge::world::Scope;
use relay_fluxer_bridge::{Dispatch, Request, Response};
use relay_protocol::{
    Bootstrap, ChannelPermission, PERMISSION_ADMIN, PERMISSION_CHANNELS, PERMISSION_MEMBERS,
};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use zeroize::Zeroizing;

#[path = "guild_images.rs"]
mod images;

pub(super) const AREA: Area = Area {
    name: "guild_admin",
    rest,
    media: images::media,
    on_update,
    ready,
    guild,
    invoke,
    features,
    ..Area::NONE
};

#[path = "guild_notifications.rs"]
mod notifications;

fn load_notifications(core: &Core) {
    if STATE.with(|state| state.borrow().notifications_loaded) {
        return;
    }
    let saved = notifications::load(core.data_dir());
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.notifications_loaded = true;
        for (server_id, settings) in saved {
            state.notifications.entry(server_id).or_insert(settings);
        }
    });
}

/// Saved notification settings go back to the page with READY.
fn ready(core: &mut Core, ready: &mut Value) {
    load_notifications(core);
    let saved: Vec<(String, Value)> = STATE.with(|state| {
        state
            .borrow()
            .notifications
            .iter()
            .map(|(server, settings)| (server.clone(), settings.clone()))
            .collect()
    });
    let known: Vec<String> = core.servers().iter().map(|b| b.server_id.clone()).collect();
    let entries = saved
        .into_iter()
        .filter(|(server, _)| known.contains(server))
        .map(|(server, settings)| (guild_id(core, &server), settings))
        .collect();
    notifications::fill_ready(ready, entries);
}

/// What Fluxer would otherwise hold back. Relay's server keeps at most 250 emoji and 250 stickers per community
/// (`relay-server` assets.rs).
fn features(features: &mut relay_fluxer_bridge::discovery::Features) {
    features.limits.insert("max_guild_emojis", 250);
    features.limits.insert("max_guild_stickers", 250);
    // Every member can have a profile banner (a still picture).
    features.limits.insert("feature_animated_banner", 1);
}

/// What this area keeps per community beyond the core's last `Bootstrap`.
#[derive(Default)]
struct Community {
    categories: Vec<Category>,
    rules: HashMap<String, Vec<ChannelPermission>>,
    members: Option<Vec<AdminMember>>,
    /// Loads on their way; the guild is refreshed when the last one lands.
    loading: usize,
    loaded: bool,
}

/// One plan's calls, run one at a time.
struct Running {
    ticket: Ticket,
    server_id: String,
    calls: Vec<RelayCall>,
    next: usize,
    mode: Mode,
    reply: Reply,
    results: Vec<Result<Value, String>>,
}

enum Load {
    Categories,
    Rules(String),
    Members,
}

enum Pending {
    Plan(Box<Running>),
    /// The view lacked data; route `request` again once it is stored.
    Fetch {
        ticket: Ticket,
        request: Box<Request>,
        server_id: String,
        what: Fetch,
    },
    /// An invitation on its way to a friend's direct conversation.
    SendInvite {
        ticket: Ticket,
        server_id: String,
        to: String,
    },
    Invite {
        ticket: Ticket,
        server_id: String,
        channel_id: String,
    },
    Load {
        server_id: String,
        what: Load,
    },
}

#[derive(Default)]
struct State {
    communities: HashMap<String, Community>,
    pending: HashMap<u64, Pending>,
    /// Invitation links by handle. Memory only, never logged.
    handles: Handles,
    /// Per-community notification settings by server id, saved on this PC
    /// (mapping §11). Read from disk on first use.
    notifications: HashMap<String, Value>,
    notifications_loaded: bool,
    /// Webhook addresses by webhook snowflake, kept from the one answer that
    /// shows them (made or new secret). Memory only, never sent to the page.
    webhook_addresses: HashMap<String, Zeroizing<String>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

static EMPTY: std::sync::LazyLock<Community> = std::sync::LazyLock::new(Community::default);

// Views

fn view_of<'a>(
    bootstrap: &'a Bootstrap,
    community: &'a Community,
    reply_mention: u8,
    now_ms: u64,
) -> CommunityView<'a> {
    CommunityView {
        bootstrap,
        categories: &community.categories,
        channel_rules: &community.rules,
        admin_members: community.members.as_deref(),
        reply_mention,
        now_ms,
    }
}

/// The person's own "Reply mention preference" in one community.
fn reply_mention(core: &mut Core, server_id: &str) -> u8 {
    let guild = guild_id(core, server_id);
    super::people::reply_mention(core, &guild)
}

/// The pure layer's answer for `request`, with views over every signed-in
/// community.
fn plan_for(core: &mut Core, request: &Request) -> Option<Plan> {
    let bootstraps: Vec<Bootstrap> = core.servers().to_vec();
    let now = core.now_ms();
    let mentions: Vec<u8> = bootstraps
        .iter()
        .map(|b| reply_mention(core, &b.server_id))
        .collect();
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let State {
            communities,
            handles,
            ..
        } = &mut *state;
        let views: Vec<CommunityView> = bootstraps
            .iter()
            .zip(mentions)
            .map(|(b, mention)| {
                let community = communities.get(&b.server_id).unwrap_or(&EMPTY);
                view_of(b, community, mention, now)
            })
            .collect();
        routes::route(request, core.ids(), &views, handles)
    })
}

/// Run `f` with the view of one community.
fn with_view<T>(
    core: &mut Core,
    server_id: &str,
    f: impl FnOnce(&mut Core, &CommunityView) -> T,
) -> Option<T> {
    let bootstrap = core.server(server_id)?.clone();
    let now = core.now_ms();
    let mention = reply_mention(core, server_id);
    Some(STATE.with(|state| {
        let state = state.borrow();
        let community = state.communities.get(server_id).unwrap_or(&EMPTY);
        f(core, &view_of(&bootstrap, community, mention, now))
    }))
}

fn origin(core: &Core, server_id: &str) -> Option<CommandOrigin> {
    Some(CommandOrigin {
        url: core.server_url(server_id)?.to_owned(),
        server_id: server_id.to_owned(),
        user_id: core.server(server_id)?.user.id.clone(),
    })
}

fn admin_method(method: Method) -> AdminMethod {
    match method {
        Method::Get => AdminMethod::Get,
        Method::Post => AdminMethod::Post,
        Method::Put => AdminMethod::Put,
        Method::Patch => AdminMethod::Patch,
        Method::Delete => AdminMethod::Delete,
    }
}

/// Send one call; the answer comes back as `AdminResult` or `RequestFailed`.
fn send_call(core: &mut Core, server_id: &str, call: &RelayCall) -> Result<u64, Response> {
    let Some(origin) = origin(core, server_id) else {
        return Err(not_connected());
    };
    let request_id = core.request_id();
    core.on_server(
        server_id,
        Command::Admin {
            origin,
            method: admin_method(call.method),
            path: call.path.clone(),
            body: call.body.clone(),
            request_id,
        },
    )?;
    Ok(request_id)
}

fn not_connected() -> Response {
    Response::error(
        503,
        "RELAY_NOT_CONNECTED",
        "Relay is not connected to this community right now.",
    )
}

fn failed(error: &str) -> Response {
    Response::error(400, "RELAY_REQUEST_FAILED", error)
}

/// Answer now, or complete an existing ticket.
fn finish(core: &mut Core, ticket: Option<Ticket>, response: Response) -> Outcome {
    match ticket {
        Some(ticket) => {
            core.complete(ticket, response);
            Outcome::Later(ticket)
        }
        None => Outcome::Now(response),
    }
}

fn ticket(core: &mut Core, existing: Option<Ticket>) -> Ticket {
    existing.unwrap_or_else(|| core.defer())
}

// REST

fn rest(core: &mut Core, request: &Request) -> Option<Outcome> {
    let plan = plan_for(core, request)?;
    Some(carry_out(core, request, plan, None, false))
}

/// Carry out a plan. `existing` is the ticket of a request routed again
/// after a fetch; `retried` stops a second fetch for the same request.
fn carry_out(
    core: &mut Core,
    request: &Request,
    plan: Plan,
    existing: Option<Ticket>,
    retried: bool,
) -> Outcome {
    match plan {
        Plan::Answer(response) => finish(core, existing, response),
        Plan::Calls {
            server_id,
            calls,
            mode,
            reply,
        } => start_calls(core, existing, server_id, calls, mode, reply),
        Plan::Fetch { server_id, what } => {
            if retried {
                return finish(
                    core,
                    existing,
                    failed("Relay did not return what this needs"),
                );
            }
            match send_call(core, &server_id, &what.call()) {
                Ok(request_id) => {
                    let ticket = ticket(core, existing);
                    pend(
                        request_id,
                        Pending::Fetch {
                            ticket,
                            request: Box::new(request.clone()),
                            server_id,
                            what,
                        },
                    );
                    Outcome::Later(ticket)
                }
                Err(response) => finish(core, existing, response),
            }
        }
        Plan::CreateInvite {
            server_id,
            channel_id,
            limits,
        } => {
            // Relay's invitations are for the whole community; the channel
            // only says where the dialog was opened.
            let Some(origin) = origin(core, &server_id) else {
                return finish(core, existing, not_connected());
            };
            let request_id = core.request_id();
            let command = match limits {
                Some((max_uses, expires_in)) => Command::InviteWith {
                    origin,
                    request_id,
                    max_uses,
                    expires_in,
                },
                None => Command::Invite {
                    origin,
                    request_id: Some(request_id),
                },
            };
            if let Err(response) = core.on_server(&server_id, command) {
                return finish(core, existing, response);
            }
            let ticket = ticket(core, existing);
            pend(
                request_id,
                Pending::Invite {
                    ticket,
                    server_id,
                    channel_id,
                },
            );
            Outcome::Later(ticket)
        }
        Plan::SendInvite { server_id, to } => {
            let Some(origin) = origin(core, &server_id) else {
                return finish(core, existing, not_connected());
            };
            // Always a fresh one for one person, also in an open community.
            let request_id = core.request_id();
            let command = Command::Invite { origin, request_id: Some(request_id) };
            if let Err(response) = core.on_server(&server_id, command) {
                return finish(core, existing, response);
            }
            let ticket = ticket(core, existing);
            pend(request_id, Pending::SendInvite { ticket, server_id, to });
            Outcome::Later(ticket)
        }
        Plan::Leave { server_id } => {
            // Relay has no self-leave on the server: "Remove from this PC",
            // the same as the Network tab (forgets the sign-in, drops the
            // guild, switches away from it, refuses the last one).
            match super::relay_only::remove_community(core, &server_id) {
                Ok(()) => {
                    STATE.with(|state| state.borrow_mut().communities.remove(&server_id));
                    finish(core, existing, Response::no_content())
                }
                Err(error) => finish(
                    core,
                    existing,
                    Response::error(400, "RELAY_CANNOT_REMOVE", &error.message),
                ),
            }
        }
        // Joining needs Relay's own join screen (account on that server,
        // device check); it is not part of Fluxer's invite page.
        Plan::Join { .. } => finish(
            core,
            existing,
            Response::error(
                400,
                "RELAY_JOIN_FLOW",
                "Open the invitation in Relay's join screen to join this community.",
            ),
        ),
        Plan::NotificationSettings { server_id, body } => {
            let guild_id = guild_id(core, &server_id);
            load_notifications(core);
            let (settings, all) = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let entry = state
                    .notifications
                    .entry(server_id)
                    .or_insert_with(|| json!({}));
                notifications::merge(entry, &body);
                let mut settings = entry.clone();
                settings["guild_id"] = json!(guild_id);
                (settings, state.notifications.clone())
            });
            notifications::save(core, &all);
            core.dispatch(Dispatch {
                event: "USER_GUILD_SETTINGS_UPDATE",
                data: settings.clone(),
            });
            finish(core, existing, Response::ok(settings))
        }
        Plan::ReplyMention { server_id, flags } => {
            let guild = guild_id(core, &server_id);
            super::people::set_reply_mention(core, &guild, flags);
            let member = with_view(core, &server_id, |core, view| {
                let own = view.bootstrap.user.clone();
                model::member(core.ids(), view, &own)
            });
            let response = member.map_or_else(not_connected, Response::ok);
            finish(core, existing, response)
        }
        Plan::Report { server_id, report } => {
            let mut body = json!({
                "reported_id": report.reported_user.clone().unwrap_or_default(),
                "reason": report.reason,
                // The decrypted copy lives with the messaging area; until it
                // is handed over the report goes without text (mapping §12).
                "evidence": "",
                "share_evidence": report.share,
            });
            if let Some(message_id) = &report.message_id {
                body["message_id"] = json!(message_id);
            }
            start_calls(
                core,
                existing,
                server_id,
                vec![RelayCall::new(Method::Post, "/api/reports", body)],
                Mode::Chain,
                Reply::NoContent,
            )
        }
    }
}

fn start_calls(
    core: &mut Core,
    existing: Option<Ticket>,
    server_id: String,
    calls: Vec<RelayCall>,
    mode: Mode,
    reply: Reply,
) -> Outcome {
    let Some(first) = calls.first() else {
        let response = with_view(core, &server_id, |core, view| {
            let caps = Capabilities::of(view.bootstrap);
            plan::respond(&reply, &[], core.ids(), view, &caps)
        })
        .unwrap_or_else(not_connected);
        return finish(core, existing, response);
    };
    match send_call(core, &server_id, first) {
        Ok(request_id) => {
            let ticket = ticket(core, existing);
            pend(
                request_id,
                Pending::Plan(Box::new(Running {
                    ticket,
                    server_id,
                    calls,
                    next: 1,
                    mode,
                    reply,
                    results: Vec::new(),
                })),
            );
            Outcome::Later(ticket)
        }
        Err(response) => finish(core, existing, response),
    }
}

fn pend(request_id: u64, pending: Pending) {
    STATE.with(|state| state.borrow_mut().pending.insert(request_id, pending));
}

fn take(request_id: u64) -> Option<Pending> {
    STATE.with(|state| state.borrow_mut().pending.remove(&request_id))
}

fn guild_id(core: &mut Core, server_id: &str) -> String {
    let own = core
        .server(server_id)
        .map(|b| b.user.id.clone())
        .unwrap_or_default();
    let scope = Scope {
        server_id,
        own_user_id: &own,
        now_ms: core.now_ms(),
    };
    scope.guild_id(core.ids())
}

// Updates

fn on_update(core: &mut Core, update: &Update) {
    match update {
        Update::AssetBytes { .. } => images::on_update(core, update),
        Update::AdminResult { request_id, data } => {
            if let Some(pending) = take(*request_id) {
                answered(core, pending, Ok(data.clone()));
            }
        }
        Update::RequestFailed { request_id, error } => {
            if let Some(pending) = take(*request_id) {
                answered(core, pending, Err(error.clone()));
            }
        }
        Update::Invite {
            code,
            request_id: Some(request_id),
            proof,
            ..
        } => {
            match take(*request_id) {
                Some(Pending::Invite { ticket, server_id, channel_id }) => {
                    let response = invitation(core, &server_id, &channel_id, code, proof.clone());
                    core.complete(ticket, response);
                }
                Some(Pending::SendInvite { ticket, server_id, to }) => {
                    send_invitation(core, ticket, &server_id, &to, code, proof.clone())
                }
                _ => {}
            }
        }
        Update::InviteFailed {
            request_id, error, ..
        } => {
            if let Some(Pending::Invite { ticket, .. } | Pending::SendInvite { ticket, .. }) = take(*request_id) {
                core.complete(ticket, failed(error));
            }
        }
        Update::Connected { bootstrap, .. } | Update::AccountLoginComplete { bootstrap, .. } => {
            load(core, &bootstrap.server_id.clone(), true)
        }
        Update::Bootstrap(bootstrap) => load(core, &bootstrap.server_id.clone(), false),
        _ => {}
    }
}

fn answered(core: &mut Core, pending: Pending, result: Result<Value, String>) {
    match pending {
        Pending::Plan(mut running) => {
            if let (Err(error), Mode::Chain) = (&result, running.mode) {
                return core.complete(running.ticket, failed(error));
            }
            running.results.push(result);
            next_call(core, running);
        }
        Pending::Fetch {
            ticket,
            request,
            server_id,
            what,
        } => {
            let data = match result {
                Ok(data) => data,
                Err(error) => return core.complete(ticket, failed(&error)),
            };
            store(&server_id, &what, data);
            match plan_for(core, &request) {
                Some(plan) => {
                    carry_out(core, &request, plan, Some(ticket), true);
                }
                None => core.complete(ticket, failed("Relay could not answer this")),
            }
        }
        Pending::Invite { ticket, .. } | Pending::SendInvite { ticket, .. } => {
            // A refused `Command::Invite` comes back as `RequestFailed`.
            let error = result.err().unwrap_or_default();
            core.complete(ticket, failed(&error));
        }
        Pending::Load { server_id, what } => {
            let done = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let community = state.communities.entry(server_id.clone()).or_default();
                if let Ok(data) = result {
                    match what {
                        Load::Categories => {
                            community.categories = serde_json::from_value(data).unwrap_or_default()
                        }
                        Load::Rules(channel) => {
                            let entries =
                                serde_json::from_value(data["entries"].clone()).unwrap_or_default();
                            community.rules.insert(channel, entries);
                        }
                        Load::Members => {
                            community.members = serde_json::from_value(data).ok();
                        }
                    }
                }
                community.loading = community.loading.saturating_sub(1);
                community.loading == 0
            });
            if done {
                core.publish_snapshot(&server_id, false);
            }
        }
    }
}

fn next_call(core: &mut Core, mut running: Box<Running>) {
    if running.next >= running.calls.len() {
        let mutated = running.calls.iter().any(|c| c.method != Method::Get);
        let server_id = running.server_id.clone();
        let response = with_view(core, &server_id, |core, view| {
            let caps = Capabilities::of(view.bootstrap);
            plan::respond(&running.reply, &running.results, core.ids(), view, &caps)
        })
        .unwrap_or_else(not_connected);
        let mut response = response;
        if let Some((hook, path)) = plan::take_webhook_secret(&mut response) {
            if let Some(base) = core.server_url(&server_id) {
                let address = Zeroizing::new(format!("{}{path}", base.trim_end_matches('/')));
                STATE.with(|state| state.borrow_mut().webhook_addresses.insert(hook, address));
            }
        }
        core.complete(running.ticket, response);
        if mutated {
            // Categories, channel rules and the moderator member list are not
            // in Relay's snapshot; read them again after a change.
            load(core, &server_id, true);
        }
        return;
    }
    let mut call = running.calls[running.next].clone();
    running.next += 1;
    if let Some(Ok(first)) = running.results.first() {
        match routes::follow_up_path(&call.path, first) {
            Some(path) => call.path = path,
            None => {
                return core.complete(
                    running.ticket,
                    failed("Relay did not return the new channel"),
                )
            }
        }
    }
    match send_call(core, &running.server_id.clone(), &call) {
        Ok(request_id) => pend(request_id, Pending::Plan(running)),
        Err(response) => core.complete(running.ticket, response),
    }
}

fn store(server_id: &str, what: &Fetch, data: Value) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let community = state.communities.entry(server_id.to_owned()).or_default();
        match what {
            Fetch::Categories => {
                community.categories = serde_json::from_value(data).unwrap_or_default()
            }
            Fetch::ChannelRules(channel) => {
                let entries = serde_json::from_value(data["entries"].clone()).unwrap_or_default();
                community.rules.insert(channel.clone(), entries);
            }
        }
    });
}

/// Read what Relay's snapshot lacks: categories for everyone, channel rules
/// for channel managers, the member list for moderators. `again` reloads a
/// community that was loaded before.
fn load(core: &mut Core, server_id: &str, again: bool) {
    let Some(bootstrap) = core.server(server_id) else {
        return;
    };
    let permissions = bootstrap.permissions;
    let channels: Vec<String> = bootstrap
        .channels
        .iter()
        // Voice companions use their parent's rules.
        .filter(|channel| channel.voice_parent_id.is_none())
        .map(|channel| channel.id.clone())
        .collect();
    let busy = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let community = state.communities.entry(server_id.to_owned()).or_default();
        let skip = community.loading > 0 || (community.loaded && !again);
        if !skip {
            community.loaded = true;
        }
        skip
    });
    if busy {
        return;
    }
    let manages_channels = permissions & (PERMISSION_CHANNELS | PERMISSION_ADMIN) != 0;
    let moderates = permissions & (PERMISSION_MEMBERS | PERMISSION_ADMIN) != 0;
    let mut wanted = vec![(Load::Categories, "/api/categories".to_owned())];
    if manages_channels {
        for channel in channels {
            let path = format!("/api/channels/{channel}/permissions");
            wanted.push((Load::Rules(channel), path));
        }
    }
    if moderates {
        wanted.push((Load::Members, "/api/members".to_owned()));
    }
    let mut sent = 0;
    for (what, path) in wanted {
        let call = RelayCall::new(Method::Get, path, Value::Null);
        if let Ok(request_id) = send_call(core, server_id, &call) {
            sent += 1;
            pend(
                request_id,
                Pending::Load {
                    server_id: server_id.to_owned(),
                    what,
                },
            );
        }
    }
    STATE.with(|state| {
        if let Some(community) = state.borrow_mut().communities.get_mut(server_id) {
            community.loading = sent;
            if sent == 0 {
                community.loaded = false;
            }
        }
    });
}

// Invitations

/// Build the link, keep it here, and answer with a handle.
fn invitation(
    core: &mut Core,
    server_id: &str,
    channel_id: &str,
    code: &str,
    proof: Option<crate::invite_proof::InviteProof>,
) -> Response {
    let link = match invitation_link(core, server_id, code, proof) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let handle = STATE.with(|state| {
        state.borrow_mut().handles.register(
            link,
            Origin::Created {
                server_id: server_id.to_owned(),
            },
        )
    });
    let known = with_view(core, server_id, |core, view| {
        let caps = Capabilities::of(view.bootstrap);
        (
            model::properties(core.ids(), view, &caps),
            model::landing_channel(core.ids(), view, Some(channel_id)),
        )
    });
    let (guild, channel) = known.unzip();
    Response::ok(routes::handle_invite(&handle, guild, channel))
}

const NOT_PRIVATE: &str =
    "This conversation is not end-to-end encrypted, so the people who run its server could use the invitation themselves. Copy the invitation and send it another way.";

/// Send an invitation as an ordinary message in a friend's conversation.
fn send_invitation(
    core: &mut Core,
    ticket: Ticket,
    server_id: &str,
    to: &str,
    code: &str,
    proof: Option<crate::invite_proof::InviteProof>,
) {
    // The secret in an encrypted community's invitation vouches for whoever
    // uses it: it only travels where nobody but the friend can read it.
    if proof.is_some() && !super::messaging::is_private(core, to) {
        return core.complete(ticket, failed(NOT_PRIVATE));
    }
    let name = core.server(server_id).map(|server| server.server_name.clone()).unwrap_or_default();
    match invitation_link(core, server_id, code, proof) {
        Ok(link) => super::messaging::send_text(core, ticket, to, invitation_text(&name, &link)),
        Err(response) => core.complete(ticket, response),
    }
}

/// The community's name as the text of the link, without what would end it.
fn invitation_text(name: &str, link: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control() && !"[]()<>*_~`|\\\"".contains(*c)).take(80).collect();
    let name = if name.trim().is_empty() { "my community" } else { name.trim() };
    format!("Here is your invitation. It works once, for 24 hours: [Join {name} on Relay]({link})")
}

/// The Relay invitation a web link is, if it is one.
fn invitation_in(address: &str) -> Option<String> {
    if !address.starts_with(crate::invitation::BROWSER_INVITATION_URL) {
        return None;
    }
    Some(crate::invitation::Invitation::parse(address).ok()?.link())
}

fn invitation_link(
    core: &mut Core,
    server_id: &str,
    code: &str,
    proof: Option<crate::invite_proof::InviteProof>,
) -> Result<String, Response> {
    let (Some(url), Some(bootstrap)) = (
        core.server_url(server_id).map(str::to_owned),
        core.server(server_id).cloned(),
    ) else {
        return Err(not_connected());
    };
    // A server on this PC is invited to by the way it is shared, as the
    // Relay-only invite flow: iroh first, then Tailscale. Its own
    // 127.0.0.1 address works only on this PC, so it never goes in a link:
    // on a friend's PC it reaches their own Relay and the join fails.
    let iroh = crate::iroh_route::hosted_status(server_id);
    let address = match invite_address(&url, iroh.map(|r| r.address()), || {
        crate::local_host::shared_address(server_id)
    }) {
        Ok(address) => address,
        Err(error) => return Err(failed(error)),
    };
    let link = crate::invitation::Invitation::new(&address, server_id, code).and_then(|invite| {
        let invite = invite.with_authority(crate::host_route::bootstrap_pin(
            &url,
            server_id,
            bootstrap.host_authority.as_ref(),
            None,
        )?)?;
        Ok(match crate::iroh_route::for_invitation(server_id, &address)? {
            Some(route) => invite.with_iroh(route),
            None => invite,
        })
    });
    let mut invitation = match link {
        Ok(invitation) => invitation,
        Err(error) => return Err(failed(&error)),
    };
    if let Some(proof) = proof {
        invitation = invitation.with_proof(proof);
    }
    Ok(invitation.for_sharing().browser_link())
}

pub(crate) const NOT_SHARED_YET: &str =
    "Friends cannot reach this server yet. Open Server settings, Hosting and choose Let friends join.";

/// The address a link names. A server on this PC needs its iroh or Tailscale
/// address; its local address is refused instead of shared.
fn invite_address(
    url: &str,
    iroh: Option<String>,
    shared: impl FnOnce() -> Option<String>,
) -> Result<String, &'static str> {
    if !crate::local_host::is_local_url(url) {
        return Ok(url.to_owned());
    }
    iroh.or_else(shared).ok_or(NOT_SHARED_YET)
}

// Guild objects

fn guild(core: &mut Core, server_id: &str, guild: &mut Value) {
    with_view(core, server_id, |core, view| {
        events::fill_guild(core.ids(), view, guild)
    });
    images::prefetch(core, server_id);
}

// relay.invoke

fn invoke(core: &mut Core, id: u64, method: &str, params: &Value) -> bool {
    let result = match method {
        // Copy a link made here; the link itself never reaches the page.
        "guild_admin.copyInvite" => {
            let handle = params["handle"].as_str().unwrap_or_default();
            let link = STATE.with(|state| {
                state
                    .borrow()
                    .handles
                    .get(handle)
                    .filter(|entry| matches!(entry.origin, Origin::Created { .. }))
                    .map(|entry| entry.link.clone())
            });
            match link {
                Some(link) => arboard::Clipboard::new()
                    .and_then(|mut clipboard| clipboard.set_text(link))
                    .map(|_| json!({"copied": true}))
                    .map_err(|_| ("CLIPBOARD", "Relay could not use the clipboard.")),
                None => Err(("UNKNOWN_INVITE", "This invitation is no longer here.")),
            }
        }
        // A clicked invitation in a message opens the join screen, which
        // still checks the server and asks before anything is joined.
        "guild_admin.openInvitation" => {
            match invitation_in(params["link"].as_str().unwrap_or_default()) {
                Some(link) => {
                    core.open_invitation(link);
                    Ok(json!({"opened": true}))
                }
                None => Err(("INVALID_INVITE", "This invitation link is not complete.")),
            }
        }
        // Copy a webhook's address, kept from when it was made or renewed.
        "guild_admin.copyWebhook" => {
            let hook = params["webhook_id"].as_str().unwrap_or_default();
            let address = STATE.with(|state| {
                state
                    .borrow()
                    .webhook_addresses
                    .get(hook)
                    .map(|a| a.to_string())
            });
            match address {
                Some(address) => arboard::Clipboard::new()
                    .and_then(|mut clipboard| clipboard.set_text(address))
                    .map(|_| json!({"copied": true}))
                    .map_err(|_| ("CLIPBOARD", "Relay could not use the clipboard.")),
                None => Err((
                    "NO_WEBHOOK_ADDRESS",
                    "Relay shows a webhook's address only right after it is made. Make a new secret to get a new address.",
                )),
            }
        }
        // A pasted invitation: check it, keep it, hand back a handle.
        "guild_admin.registerInvitation" => {
            let text = params["text"].as_str().unwrap_or_default();
            match crate::invitation::Invitation::parse(text) {
                Ok(_) => {
                    let handle = STATE.with(|state| {
                        state
                            .borrow_mut()
                            .handles
                            .register(text.trim().to_owned(), Origin::Pasted)
                    });
                    Ok(json!({"handle": handle}))
                }
                Err(_) => Err((
                    "INVALID_INVITATION",
                    "Use the Relay invitation link your friend sent you.",
                )),
            }
        }
        _ => return false,
    };
    core.deliver(&match result {
        Ok(value) => json!({"kind": "result", "id": id, "ok": true, "value": value}),
        Err((code, message)) => json!({
            "kind": "result", "id": id, "ok": false,
            "error": {"code": code, "message": message}
        }),
    });
    true
}

#[cfg(test)]
mod invite_address_tests {
    use super::*;

    #[test]
    fn a_server_on_this_pc_never_shares_its_local_address() {
        let local = "http://127.0.0.1:4580";
        let iroh = Some("http://abc.iroh:4580".to_owned());
        assert_eq!(invite_address(local, iroh, || None).unwrap(), "http://abc.iroh:4580");
        let shared = || Some("http://100.64.0.1:4580".to_owned());
        assert_eq!(invite_address(local, None, shared).unwrap(), "http://100.64.0.1:4580");
        assert_eq!(invite_address(local, None, || None), Err(NOT_SHARED_YET));
        let remote = "https://relay.example.org";
        assert_eq!(invite_address(remote, None, || None).unwrap(), remote);
    }
}

#[cfg(test)]
mod invitation_text_tests {
    #[test]
    fn a_community_name_cannot_change_where_the_link_goes() {
        let link = "https://thebengine.github.io/Relay/#v=1";
        let text = super::invitation_text("Ana](https://evil.example)[", link);
        assert_eq!(text.matches("](").count(), 1, "{text}");
        assert!(text.ends_with(&format!(" on Relay]({link})")), "{text}");
        assert!(super::invitation_text("  ", link).contains("[Join my community on Relay]"));
    }

    #[test]
    fn a_clicked_invitation_stays_in_relay_and_other_links_do_not() {
        let id = "123e4567-e89b-42d3-a456-426614174000";
        let invitation =
            crate::invitation::Invitation::new("https://a.example", id, "synthetic-code").unwrap();
        assert_eq!(super::invitation_in(&invitation.browser_link()), Some(invitation.link()));
        assert_eq!(super::invitation_in("https://thebengine.github.io/Relay/"), None);
        assert_eq!(super::invitation_in("https://a.example/#v=1"), None);
    }
}

#[cfg(test)]
mod reply_mention_tests {
    use super::*;

    #[test]
    fn a_community_preference_is_saved_and_comes_back_with_the_guild() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = Core::for_test(
            dir.path(),
            serde_json::from_value(json!({
                "server_name": "Server",
                "server_id": "srv",
                "user": {"id": "me", "username": "benjamin", "role": "member"},
                "members": [
                    {"id": "me", "username": "benjamin", "role": "member"},
                    {"id": "friend", "username": "alice", "role": "member"}
                ],
                "channels": [], "voice_members": []
            }))
            .unwrap(),
        );
        let id = guild_id(&mut core, "srv");
        let request = Request {
            method: "PATCH".into(),
            path: format!("/guilds/{id}/members/@me"),
            query: vec![],
            raw: Default::default(),
            body: json!({"mention_flags": 2}),
        };
        let Some(Outcome::Now(answer)) = rest(&mut core, &request) else {
            panic!("no answer at once")
        };
        assert_eq!(answer.status, 200, "{:?}", answer.body);
        assert_eq!(answer.body["mention_flags"], 2);
        assert_eq!(answer.body["user"]["username"], "benjamin");

        // READY and GUILD_CREATE carry it, for the person alone.
        let bootstrap = core.server("srv").unwrap().clone();
        let scope = Scope {
            server_id: "srv",
            own_user_id: "me",
            now_ms: 1,
        };
        let mut shown = relay_fluxer_bridge::world::guild(&scope, core.ids(), &bootstrap);
        guild(&mut core, "srv", &mut shown);
        for member in shown["members"].as_array().unwrap() {
            let own = member["user"]["username"] == "benjamin";
            assert_eq!(member["mention_flags"].as_u64().unwrap_or(0), if own { 2 } else { 0 });
        }
        let saved = relay_fluxer_bridge::people::local::Local::open(dir.path()).unwrap();
        assert_eq!(saved.reply_mention(&id), 2);
    }
}
