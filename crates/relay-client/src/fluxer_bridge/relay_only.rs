//! The Relay-only channel (`relay.invoke`) wired to Relay's core: the
//! screens only Relay has (encryption, message protection, help and the other
//! Relay settings). The page's TypeScript is in `ui/fluxer/relay/`, the method
//! list in `relay_fluxer_bridge::relay_host::methods`, and the adapters that
//! turn Relay's state into what the page draws in `crate::relay_web`.
//!
//! Methods of the catalogue without a handler here answer `not_available`,
//! so the page shows them as "not in this version yet" instead of failing.

use super::{Area, Core};
use crate::e2ee::CryptoUiStatus;
use crate::network::{Command, CommandOrigin, Update};
use crate::relay_web::e2ee::{self, E2eeView};
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::relay_host::methods::{self, Owner};
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, ErrorCode, Invoke, Outgoing};
use relay_protocol::{Bootstrap, ProtectionLevel};
use serde_json::{json, Value};
use std::cell::RefCell;

#[path = "relay_only_access.rs"]
mod access;
#[path = "relay_only_account.rs"]
mod account;
#[path = "relay_only_backups.rs"]
mod backups;
#[path = "relay_only_chat_features.rs"]
mod chat_features;
#[path = "relay_only_diagnostics.rs"]
mod diagnostics;
#[path = "relay_only_discord.rs"]
mod discord;
#[path = "relay_only_flows.rs"]
mod flows;
#[path = "relay_only_friends.rs"]
mod friends;
#[path = "relay_only_game_activity.rs"]
mod game_activity;
#[path = "relay_only_i18n.rs"]
pub(crate) mod i18n;
#[path = "relay_only_history.rs"]
mod history;
#[path = "relay_only_hosting.rs"]
mod hosting;
#[path = "relay_only_hosts.rs"]
mod hosts;
#[path = "relay_only_invites.rs"]
mod invites;
#[path = "relay_only_local_watch.rs"]
mod local_watch;
#[path = "relay_only_panels.rs"]
mod panels;
#[path = "relay_only_route.rs"]
mod route;
#[path = "relay_only_settings.rs"]
pub(super) mod settings;
#[path = "relay_only_sounds.rs"]
pub(super) mod sounds;
#[path = "relay_only_squads.rs"]
mod squads;
#[path = "relay_only_storage.rs"]
mod storage;
#[path = "relay_only_two_step.rs"]
mod two_step;
#[path = "relay_only_updates.rs"]
pub(super) mod updates;
#[path = "relay_only_uploads.rs"]
mod uploads;

pub(super) const AREA: Area = Area {
    name: "relay_only",
    rest,
    on_update,
    invoke,
    tick,
    ..Area::NONE
};

/// What this area remembers between calls. The bridge runs on one thread.
#[derive(Default)]
struct State {
    /// The last encryption status from Relay's core.
    crypto: Option<CryptoUiStatus>,
    /// A refresh was asked for and has not been answered.
    crypto_asked: bool,
    /// The community the Relay settings are about (`communities.switch`),
    /// by server URL: the one on screen when a page of the settings was
    /// opened, or else the one chosen since. None: the first signed-in one.
    selected_url: Option<String>,
    /// The server on screen at the last look, and whether another was chosen since.
    on_screen: Option<String>,
    chosen: bool,
    /// The open-mode consent last handed to the core, per server id.
    consent_sent: std::collections::HashMap<String, Option<u64>>,
    /// Screens Relay asked the page to open, oldest first (`screens.take`).
    screens: std::collections::VecDeque<Value>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    static DISPATCH: Dispatcher<Core> = dispatcher();
}

fn dispatcher() -> Dispatcher<Core> {
    let mut d = Dispatcher::new();
    d.register("e2ee.status", e2ee_status)
        .register("e2ee.people", e2ee_people)
        .register("e2ee.devices", e2ee_devices)
        .register("e2ee.verify.get", e2ee_verify_get)
        .register("e2ee.retry", |core, params| e2ee_action(core, "e2ee.retry", params))
        .register("e2ee.verify.confirm", |core, params| e2ee_action(core, "e2ee.verify.confirm", params))
        .register("e2ee.verify.remove", |core, params| e2ee_action(core, "e2ee.verify.remove", params))
        .register("e2ee.trust.accept", |core, params| e2ee_action(core, "e2ee.trust.accept", params))
        .register("e2ee.notice.dismiss", |core, params| e2ee_action(core, "e2ee.notice.dismiss", params))
        .register("e2ee.devices.revoke", |core, params| e2ee_action(core, "e2ee.devices.revoke", params))
        .register("e2ee.device.reset", |core, params| e2ee_action(core, "e2ee.device.reset", params))
        .register("protection.get", protection_get)
        .register("protection.set", protection_set)
        .register("e2ee.open_mode.accept", open_mode_accept)
        .register("screens.take", |_, _| Ok(STATE.with(|state| state.borrow_mut().screens.pop_front()).unwrap_or(Value::Null)))
        .register("communities.list", communities_list)
        .register("communities.problems", communities_problems)
        .register("communities.switch", communities_switch)
        .register("communities.sign_out", |core, params| communities_leave(core, params, false))
        .register("communities.remove", |core, params| communities_leave(core, params, true))
        .register("panel.get", panel_get)
        .register("panel.input", panel_input)
        .register("panel.action", panel_action);
    settings::register(&mut d);
    squads::register(&mut d);
    history::register(&mut d);
    diagnostics::register(&mut d);
    sounds::register(&mut d);
    flows::register(&mut d);
    route::register(&mut d);
    d
}

fn tick(core: &mut Core) {
    for link in core.take_invitations() {
        open_invitation(core, &link);
    }
    updates::tick(core);
    local_watch::tick(core);
    flows::tick(core);
    access::tick(core);
    history::tick(core);
    diagnostics::tick(core);
    backups::tick(core);
    account::tick(core);
    hosts::tick(core);
    game_activity::tick(core);
    sounds::tick(core);
    route::tick(core);
    let wake = core.repaint_context().clone();
    if let Some(view) = storage::tick(&wake) {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", panels::event(storage::PANEL, None, &view)).to_json());
    }
}

pub(super) fn shutdown() {
    hosts::shutdown();
}

fn rest(_: &mut Core, _: &super::Request) -> Option<super::Outcome> {
    None
}

fn invoke(core: &mut Core, id: u64, method: &str, params: &Value) -> bool {
    if methods::owner(method) != Some(Owner::RelayOnly) {
        return false;
    }
    let reply = match u32::try_from(id) {
        Ok(id) => {
            let params = match params {
                Value::Null => json!({}),
                other => other.clone(),
            };
            if method == access::METHOD && params.is_object() {
                access::invoke(core, id, &params);
                return true;
            }
            let call = Invoke { id, method: method.to_owned(), params };
            if !call.params.is_object() {
                Outgoing::Result { id, result: Err(ApiError::bad_request("Parameters must be an object.")) }
            } else {
                DISPATCH.with(|d| d.handle(core, &call))
            }
        }
        // The page counts from 1 and never gets near this; answering with a
        // cut id would reach the wrong caller.
        Err(_) => return true,
    };
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &reply.to_json());
    true
}

fn on_update(core: &mut Core, update: &Update) {
    flows::on_update(core, update);
    access::on_update(core, update);
    history::on_update(core, update);
    updates::on_update(update);
    local_watch::on_update(update);
    uploads::on_update(core, update);
    chat_features::on_update(core, update);
    backups::on_update(core, update);
    hosting::on_update(core, update);
    hosts::on_update(core, update);
    invites::on_update(core, update);
    game_activity::on_update(core, update);
    discord::on_update(core, update);
    account::on_update(core, update);
    match update {
        Update::CryptoStatus { status } => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.crypto = Some(status.clone());
                state.crypto_asked = false;
            });
            push(core, "e2ee");
        }
        // A new snapshot can change protection, ownership or the list of
        // communities: let the open pages read again.
        Update::Connected { .. } | Update::AccountLoginComplete { .. } | Update::Bootstrap(_) | Update::Disconnected => {
            if let Some(server_id) = core.active_server().map(str::to_owned) {
                let fresh = matches!(update, Update::Connected { .. } | Update::AccountLoginComplete { .. });
                sync_consent(core, &server_id, fresh);
            }
            push(core, "e2ee");
            push(core, "connection");
        }
        _ => {}
    }
}

pub(super) fn push(core: &Core, topic: &str) {
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event(topic, Value::Null).to_json());
}

// ---- screens Relay opens (R40) -------------------------------------------------

/// Opens the join flow for a relay:// link or invitation that started Relay
/// or came from a second copy of it (the foundation queues those links;
/// `tick` takes them).
pub(crate) fn open_invitation(core: &Core, link: &str) {
    open_screen(core, json!({ "kind": "join", "params": { "invitation": link } }));
}

/// Which servers are away or need a sign-in changed: the page's notice and an
/// open Connections page read it again.
pub(super) fn connections_changed(core: &mut Core) {
    push(core, "connection");
}

fn open_screen(core: &Core, request: Value) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        // A burst of links opens the latest few, not a pile of dialogs.
        while state.screens.len() >= 4 {
            state.screens.pop_front();
        }
        state.screens.push_back(request);
    });
    push(core, "screens");
}

// ---- the selected community -------------------------------------------------

/// The Relay server id behind a `guild_id` parameter, when the page passed
/// one (server settings tabs do; user settings tabs do not).
pub(super) fn community_of(core: &mut Core, params: &Value) -> Option<String> {
    let snowflake = match params.get("guild_id")? {
        Value::String(text) => text.parse::<u64>().ok()?,
        Value::Number(number) => number.as_u64()?,
        _ => return None,
    };
    match core.ids().relay_id(snowflake)? {
        (Kind::Community, id) => Some(id.to_owned()),
        _ => None,
    }
}

/// The server the Account page is about.
pub(super) fn shown_community(core: &Core) -> Option<String> {
    selected(core, None).map(|(bootstrap, _)| bootstrap.server_id.clone())
}

/// The settings were opened over this community, so they are about it. While
/// the same one stays on screen, a choice made under Network holds.
fn seen_on_screen(server_id: &str, url: &str) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if !std::mem::take(&mut state.chosen) && state.on_screen.as_deref() != Some(server_id) {
            state.selected_url = Some(url.to_owned());
        }
        state.on_screen = Some(server_id.to_owned());
    });
}

/// The community a call is about: the one named by `guild_id`, else the one
/// chosen with `communities.switch`, else the first signed-in one.
pub(super) fn selected<'c>(core: &'c Core, community: Option<&str>) -> Option<(&'c Bootstrap, &'c str)> {
    let servers = core.servers();
    let with_url = |bootstrap: &Bootstrap| core.server_url(&bootstrap.server_id);
    if let Some(id) = community {
        return servers.iter().find(|b| b.server_id == id).and_then(|b| Some((b, with_url(b)?)));
    }
    let wanted = STATE.with(|state| state.borrow().selected_url.clone());
    if let Some(url) = wanted {
        if let Some(found) = servers.iter().find(|b| with_url(b) == Some(url.as_str())) {
            return Some((found, with_url(found).unwrap_or_default()));
        }
    }
    servers.iter().find_map(|b| with_url(b).map(|url| (b, url)))
}

pub(super) fn origin_of(bootstrap: &Bootstrap, url: &str) -> CommandOrigin {
    CommandOrigin {
        url: url.to_owned(),
        server_id: bootstrap.server_id.clone(),
        user_id: bootstrap.user.id.clone(),
    }
}

fn send(core: &Core, command: Command) -> Result<Value, ApiError> {
    core.send(command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })?;
    Ok(json!({}))
}

// ---- encryption ---------------------------------------------------------------

/// Runs `read` on the encryption view of the selected community. Asks Relay
/// for a status once when none has arrived yet.
fn with_view<T>(core: &Core, community: Option<&str>, read: impl FnOnce(&E2eeView) -> T) -> T {
    let crypto = STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.crypto.is_none() && !state.crypto_asked {
            state.crypto_asked = core.network().send(Command::CryptoRefresh).is_ok();
        }
        state.crypto.clone()
    });
    let status = crypto.unwrap_or_default();
    let chosen = selected(core, community);
    let view = E2eeView {
        status: &status,
        connected: chosen.is_some(),
        open_mode: chosen.is_some_and(|(b, _)| b.protection.level == ProtectionLevel::Open),
        compatible_server: chosen.is_some_and(|(b, _)| b.capabilities.iter().any(|c| c == "e2ee_mls_v1")),
        account: chosen.map(|(b, _)| b.user.id.as_str()).unwrap_or_default(),
        community: chosen.map(|(b, _)| b.server_id.as_str()).unwrap_or_default(),
    };
    read(&view)
}

fn e2ee_status(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let community = community_of(core, params);
    Ok(with_view(core, community.as_deref(), e2ee::status))
}

fn e2ee_people(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let community = community_of(core, params);
    Ok(with_view(core, community.as_deref(), e2ee::people))
}

fn e2ee_devices(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let community = community_of(core, params);
    Ok(with_view(core, community.as_deref(), e2ee::devices))
}

fn e2ee_verify_get(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let community = community_of(core, params);
    with_view(core, community.as_deref(), |view| e2ee::verify_get(view, params))
}

/// Every `e2ee.*` action: the same command the egui page sends.
fn e2ee_action(core: &mut Core, method: &str, params: &Value) -> Result<Value, ApiError> {
    let wanted = community_of(core, params);
    let core = &*core;
    let (origin, url) = match selected(core, wanted.as_deref()) {
        Some((bootstrap, url)) => (Some(origin_of(bootstrap, url)), url.to_owned()),
        None => (None, String::new()),
    };
    let command = with_view(core, wanted.as_deref(), |view| e2ee::command(view, origin, &url, method, params))?;
    send(core, command)
}

/// History transfer between this person's devices (R7) is wired with the
/// backup work; until then the page shows why it is not offered.
/// This PC's encryption device is known (it is needed to create a backup).
pub(super) fn own_device_known() -> bool {
    STATE.with(|state| state.borrow().crypto.as_ref().is_some_and(|status| !status.own_device_id.is_empty()))
}

// ---- message protection -------------------------------------------------------

fn is_owner(bootstrap: &Bootstrap) -> bool {
    bootstrap.user.role == "admin"
}

fn protection_get(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let community = community_of(core, params);
    let Some((bootstrap, url)) = selected(core, community.as_deref()) else {
        return Ok(Value::Null);
    };
    // The person's own agreement to open mode is kept in the preferences,
    // which this window reads once the shared preference access lands.
    let accepted = saved_consent(&bootstrap.server_id, url).flatten();
    Ok(e2ee::protection(&bootstrap.protection, accepted, is_owner(bootstrap), url))
}

fn protection_set(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let community = community_of(core, params);
    let Some((bootstrap, url)) = selected(core, community.as_deref()) else {
        return Err(ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."));
    };
    if !is_owner(bootstrap) {
        return Err(ApiError::not_available("Only the community's owner can change message protection."));
    }
    e2ee::same_revision(params, bootstrap.protection.revision)?;
    let level = match params.get("level").and_then(Value::as_str) {
        Some("open") => ProtectionLevel::Open,
        Some("protected") => ProtectionLevel::Protected,
        _ => return Err(ApiError::field("level", "`level` must be open or protected.")),
    };
    let command = Command::SetProtection {
        origin: origin_of(bootstrap, url),
        level,
        expected_revision: bootstrap.protection.revision,
    };
    send(core, command)
}

// ---- open-mode consent (R6) ----------------------------------------------------

/// The saved community's agreement to the open mode: Some(None) when saved
/// without one, None when the community is not saved on this PC.
fn saved_consent(server_id: &str, url: &str) -> Option<Option<u64>> {
    let saved: Vec<crate::community::SavedCommunity> = super::media::prefs_get("communities").unwrap_or_default();
    saved.iter().find(|c| same_community(c, server_id, url)).map(|c| c.open_protection_accepted)
}

/// As the classic `saved_community_index`: by server id, or by address for an
/// entry saved before server ids were kept.
fn same_community(saved: &crate::community::SavedCommunity, server_id: &str, url: &str) -> bool {
    if saved.server_id.is_empty() {
        saved.url == url
    } else {
        saved.server_id == server_id
    }
}

fn store_consent(server_id: &str, url: &str, accepted: Option<u64>) -> Result<(), ApiError> {
    let mut saved: Vec<crate::community::SavedCommunity> = super::media::prefs_get("communities").unwrap_or_default();
    let entry = saved
        .iter_mut()
        .find(|c| same_community(c, server_id, url))
        .ok_or_else(|| ApiError::not_available("Relay can remember this only for a community saved on this PC."))?;
    entry.open_protection_accepted = accepted;
    super::media::prefs_set("communities", &saved).map_err(|error| ApiError::failed(format!("Relay could not save your choice: {error}")))
}

/// `e2ee.open_mode.accept {accepted, revision}`: this person's own choice to
/// send without end-to-end encryption while the owner's open mode lasts. It
/// applies to that one revision only (`crate::protection`).
fn open_mode_accept(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let community = community_of(core, params);
    let Some((bootstrap, url)) = selected(core, community.as_deref()) else {
        return Err(ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."));
    };
    let accepted = params.get("accepted").and_then(Value::as_bool).ok_or_else(|| ApiError::field("accepted", "`accepted` is missing"))?;
    e2ee::same_revision(params, bootstrap.protection.revision)?;
    if accepted && bootstrap.protection.level != ProtectionLevel::Open {
        return Err(ApiError::failed("This community is end-to-end encrypted again. Nothing to accept."));
    }
    let (server_id, url) = (bootstrap.server_id.clone(), url.to_owned());
    store_consent(&server_id, &url, accepted.then_some(bootstrap.protection.revision))?;
    sync_consent(core, &server_id, true);
    push(core, "e2ee");
    // The messaging area's composer bar shows the same standing; it asks
    // `messaging.protection` again on this event.
    if let Some(guild) = core.ids().existing(Kind::Community, &server_id) {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("messaging.protection", json!({ "guild_id": guild.to_string() })).to_json());
    }
    Ok(json!({}))
}

/// Hands the saved agreement to the core for the server it is connected to,
/// as the classic `sync_open_consent`: a spent agreement is dropped, and the
/// value goes out only when it changed (or `force`, after a new connection).
fn sync_consent(core: &mut Core, server_id: &str, force: bool) {
    if core.active_server() != Some(server_id) {
        return;
    }
    let Some(bootstrap) = core.server(server_id) else {
        return;
    };
    let Some(url) = core.server_url(server_id).map(str::to_owned) else {
        return;
    };
    let protection = bootstrap.protection.clone();
    let origin = origin_of(bootstrap, &url);
    let Some(accepted) = saved_consent(server_id, &url) else {
        return;
    };
    let retained = crate::protection::retained_consent(&protection, accepted);
    if retained != accepted && store_consent(server_id, &url, retained).is_err() {
        log_line!("bridge", "could not forget a spent open-mode agreement");
    }
    let value = crate::protection::consent_for(&protection, retained);
    let changed = STATE.with(|state| state.borrow_mut().consent_sent.insert(server_id.to_owned(), value) != Some(value));
    if changed || force {
        if let Err(refused) = core.send(Command::OpenConsent { origin, revision: value }) {
            log_line!("bridge", "open-mode consent not handed over: {:?}", refused.body);
            STATE.with(|state| state.borrow_mut().consent_sent.remove(server_id));
        }
    }
}

// ---- communities ----------------------------------------------------------------

/// Saved communities (no secrets) and any signed-in one that is not saved,
/// with the egui Connections page's fields. `connected`: signed in in this
/// window; `current`: the one the Relay settings are about.
fn communities_list(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    let current = selected(core, None).map(|(_, url)| url.to_owned()).unwrap_or_default();
    let signed_in: Vec<(&Bootstrap, &str)> = core
        .servers()
        .iter()
        .filter_map(|b| Some((b, core.server_url(&b.server_id)?)))
        .collect();
    let saved: Vec<crate::community::SavedCommunity> = super::media::prefs_get("communities").unwrap_or_default();
    let mut list = match crate::relay_web::connections::communities(&saved, &current) {
        Value::Object(mut object) => match object.remove("communities") {
            Some(Value::Array(list)) => list,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    for entry in &mut list {
        let url = entry["url"].as_str().unwrap_or_default().to_owned();
        let session = signed_in.iter().find(|(_, u)| *u == url);
        entry["connected"] = json!(session.is_some() && core.keeper().problem(&url).is_none());
        entry["current"] = json!(url == current);
        // A guest place: "Keep your place" and the warning before leaving.
        let saved_guest = saved.iter().any(|c| c.url == url && c.guest);
        entry["guest"] = json!(match session {
            Some((bootstrap, _)) => flows::keep_place::is_guest(bootstrap, &url),
            None => saved_guest,
        });
    }
    for (bootstrap, url) in &signed_in {
        if !saved.iter().any(|community| community.url == *url) {
            list.push(json!({
                "url": url,
                "server_id": bootstrap.server_id,
                "name": bootstrap.server_name,
                "username": bootstrap.user.username,
                "connected": true,
                "current": *url == current,
                "account_free": false,
                "guest": flows::keep_place::is_guest(bootstrap, url),
            }));
        }
    }
    let resume = page_login(
        super::media::prefs_get::<bool>(PAGE_SIGNED_OUT).unwrap_or(false),
        signed_in.iter().map(|(bootstrap, url)| (bootstrap.user.username.as_str(), *url, *url == current)),
    );
    Ok(json!({ "communities": list, "resume": resume }))
}

/// Set while the person has logged out of the window on purpose.
pub(super) const PAGE_SIGNED_OUT: &str = "page_signed_out";

/// The open login the page signs in with by itself. The page can lose its own
/// sign-in (a cleared browser profile, a start where no server answered) while
/// Relay is still signed in to servers; then nobody should have to click.
fn page_login<'a>(signed_out: bool, open: impl Iterator<Item = (&'a str, &'a str, bool)>) -> Option<String> {
    if signed_out {
        return None;
    }
    let mut open: Vec<_> = open.collect();
    open.sort_by_key(|(_, _, current)| !current);
    open.first().map(|(name, url, _)| format!("{name}@{url}"))
}

/// See [`friends::saved_login`].
pub(super) fn saved_friends_login() -> Option<(String, String, relay_protocol::User)> {
    friends::saved_login()
}

/// The servers that should be connected and are not: `state` is `away` (Relay
/// keeps trying), `refused` (with the reason), `sign_in` (the login ended),
/// `connecting` (on its way, nothing wrong yet) or `signed_out` (no login).
/// `guild_id` is the server's community in the page.
fn communities_problems(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    use super::keeper::Problem;
    let saved: Vec<crate::community::SavedCommunity> = super::media::prefs_get("communities").unwrap_or_default();
    let friends = friends::people_url();
    let mut list = Vec::new();
    let now = core.now_ms();
    let problems = core.keeper().problems(now).into_iter().map(|(url, p)| (url, Some(p)));
    let connecting = core.keeper().connecting(now).into_iter().map(|url| (url, None));
    // Signed out on purpose, or before Relay was started: no notice, but its
    // community in the page has nothing to show.
    let signed_out = saved
        .iter()
        .filter(|c| !core.keeper().knows(&c.url) && core.server(&c.server_id).is_none())
        .map(|c| (c.url.clone(), None));
    let all: Vec<_> = problems.chain(connecting).chain(signed_out).collect();
    for (url, problem) in all {
        let known = core.keeper().server_id(&url).map(str::to_owned);
        let signed_out = known.is_none();
        let server_id = known
            .or_else(|| saved.iter().find(|c| c.url == url).map(|c| c.server_id.clone()))
            .unwrap_or_default();
        let is_friends = friends.as_deref() == Some(url.as_str());
        let entry = saved.iter().find(|c| c.url == url);
        let name = core
            .server(&server_id)
            .map(|b| b.server_name.clone())
            .or_else(|| entry.map(|c| c.name.clone()))
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| url.clone());
        let (state, reason) = match problem {
            Some(Problem::Away) => ("away", None),
            Some(Problem::Refused(reason)) => ("refused", Some(reason)),
            Some(Problem::SignIn) => ("sign_in", None),
            None if signed_out => ("signed_out", None),
            None => ("connecting", None),
        };
        let guild = core.ids().existing(Kind::Community, &server_id).map(|id| id.to_string());
        list.push(json!({
            "url": url,
            "guild_id": guild,
            "name": if is_friends { "Friends".to_owned() } else { name },
            "friends": is_friends,
            "guest": entry.is_some_and(|c| c.guest),
            "state": state,
            "reason": reason,
        }));
    }
    Ok(json!({ "problems": list }))
}

fn communities_switch(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let url = relay_fluxer_bridge::relay_host::dispatch::param_str(params, "url")?;
    let known = core.servers().iter().any(|b| core.server_url(&b.server_id) == Some(url));
    if !known {
        return Err(ApiError::new(ErrorCode::NotSignedIn, "Relay is not signed in to that community in this window."));
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.selected_url = Some(url.to_owned());
        state.chosen = true;
    });
    push(core, "e2ee");
    push(core, "connection");
    Ok(json!({}))
}

/// `communities.sign_out {url}` forgets the saved sign-in and ends the session
/// on the server; the community stays in the list. `communities.remove {url}`
/// also takes it off this PC, as the classic "Remove from this device…".
/// Neither touches the server, the account, messages or encryption keys.
fn communities_leave(core: &mut Core, params: &Value, remove: bool) -> Result<Value, ApiError> {
    let url = relay_fluxer_bridge::relay_host::dispatch::param_str(params, "url")?.to_owned();
    leave(core, &url, remove)?;
    Ok(json!({}))
}

/// "Remove from this PC" for other areas (Fluxer's "Leave community" route):
/// `community` is a signed-in server id or a community address.
#[allow(dead_code)] // called by the server admin area once both branches are in main
pub(super) fn remove_community(core: &mut Core, community: &str) -> Result<(), ApiError> {
    let url = core.server_url(community).map(str::to_owned).unwrap_or_else(|| community.to_owned());
    leave(core, &url, true)
}

fn leave(core: &mut Core, url: &str, remove: bool) -> Result<(), ApiError> {
    let url = crate::community::normalize_url(url).map_err(|error| ApiError::field("url", error))?;
    let mut saved: Vec<crate::community::SavedCommunity> = super::media::prefs_get("communities").unwrap_or_default();
    let same = |other: &str| crate::community::normalize_url(other).ok().as_deref() == Some(url.as_str());
    let signed_in: Vec<(String, String)> = core
        .servers()
        .iter()
        .filter_map(|b| Some((b.server_id.clone(), core.server_url(&b.server_id)?.to_owned())))
        .collect();
    let server_id = signed_in.iter().find(|(_, u)| same(u)).map(|(id, _)| id.clone());
    if server_id.is_none() && !saved.iter().any(|c| same(&c.url)) {
        return Err(ApiError::field("url", "This community is not saved on this PC."));
    }
    // The page needs a server behind it, so the last one is signed out from
    // Fluxer's own account menu, which goes back to the sign-in page.
    let next = signed_in.iter().find(|(_, u)| !same(u)).cloned();
    let active = server_id.is_some() && core.active_server() == server_id.as_deref();
    if active && next.is_none() {
        return Err(ApiError::new(
            ErrorCode::NotAvailable,
            "This is the only community you are signed in to here. Use Log out in your account menu instead.",
        ));
    }
    if let Some(id) = &server_id {
        hosts::before_logout(core, id);
    }
    send(core, Command::ForgetCommunity { url: url.clone() })?;
    core.unkeep(&url);
    if let Some(id) = &server_id {
        drop_guild(core, id);
    }
    if active {
        if let Some((next_id, next_url)) = next {
            // Counted as a switch, so the page keeps its other guilds.
            core.switching = Some((next_id, Vec::new(), super::now_ms()));
            send(core, Command::SwitchCommunity { url: next_url })?;
        }
    }
    if remove {
        let id = server_id.clone().or_else(|| {
            saved.iter().find(|c| same(&c.url)).map(|c| c.server_id.clone())
        });
        super::messaging::forget_waiting(core, &url, id.as_deref());
        saved.retain(|c| !same(&c.url));
        let mut result = super::media::prefs_set("communities", &saved);
        let start: Option<String> = super::media::prefs_get("server");
        if start.as_deref().is_some_and(same) {
            let other = saved.first().map(|c| c.url.clone()).unwrap_or_default();
            result = result.and_then(|_| super::media::prefs_set("server", &other));
        }
        result.map_err(|error| ApiError::failed(format!("Relay could not save your settings: {error}")))?;
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.selected_url.as_deref().is_some_and(same) {
            state.selected_url = None;
        }
    });
    push(core, "connection");
    push(core, "e2ee");
    Ok(())
}

/// Takes a signed-out server off the page: Fluxer drops a guild on a
/// GUILD_DELETE without `unavailable`.
pub(super) fn drop_guild(core: &mut Core, server_id: &str) {
    if core.engine().remove_server(server_id).is_none() {
        return;
    }
    super::messaging::forget_history(core, server_id);
    core.urls.remove(server_id);
    if let Some(guild) = core.ids().existing(Kind::Community, server_id) {
        core.engine().dispatch(&relay_fluxer_bridge::Dispatch {
            event: "GUILD_DELETE",
            data: json!({ "id": guild.to_string() }),
        });
    }
}

// ---- panels -------------------------------------------------------------------

fn panel_get(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let panel = relay_fluxer_bridge::relay_host::dispatch::param_str(params, "panel")?.to_owned();
    if let Some(id) = community_of(core, &json!({ "guild_id": params["on_screen"] })) {
        if let Some(url) = core.server_url(&id).map(str::to_owned) {
            seen_on_screen(&id, &url);
        }
    }
    let community = community_of(core, params);
    let guild = params.get("guild_id").and_then(Value::as_str).map(str::to_owned);
    let view = match panel.as_str() {
        updates::PANEL => updates::get(core),
        storage::PANEL => storage::get(),
        uploads::PANEL => uploads::get(core, community.as_deref(), guild.as_deref())?,
        chat_features::PANEL => chat_features::get(core, community.as_deref(), guild.as_deref())?,
        backups::PANEL => backups::get(core, community.as_deref(), guild.as_deref())?,
        hosting::PANEL => hosting::get(core, community.as_deref(), guild.as_deref())?,
        hosts::PANEL => hosts::get(core, community.as_deref(), guild.as_deref())?,
        invites::PANEL => invites::get(core, community.as_deref(), guild.as_deref())?,
        discord::PANEL => discord::get(core, community.as_deref(), guild.as_deref())?,
        account::PANEL => account::get(core, community.as_deref(), guild.as_deref())?,
        _ => panels::get(core, &panel, community.as_deref())?,
    };
    serde_json::to_value(view).map_err(|error| ApiError::failed(error.to_string()))
}

fn panel_input(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let panel = relay_fluxer_bridge::relay_host::dispatch::param_str(params, "panel")?.to_owned();
    let community = community_of(core, params);
    let view = match panel.as_str() {
        updates::PANEL => updates::input(core, params)?,
        storage::PANEL => storage::input(params)?,
        uploads::PANEL => uploads::input(core, community.as_deref(), params)?,
        chat_features::PANEL => chat_features::input(core, community.as_deref(), params)?,
        backups::PANEL => backups::input(core, community.as_deref(), params)?,
        hosting::PANEL => hosting::input(core, community.as_deref(), params)?,
        hosts::PANEL => hosts::input(core, community.as_deref(), params)?,
        invites::PANEL => invites::input(core, community.as_deref(), params)?,
        discord::PANEL => discord::input(core, community.as_deref(), params)?,
        account::PANEL => account::input(core, community.as_deref(), params)?,
        _ => panels::input(core, &panel, community.as_deref(), params)?,
    };
    // Other open copies of this panel (another settings window) redraw.
    let guild = params.get("guild_id").and_then(Value::as_str);
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", panels::event(&panel, guild, &view)).to_json());
    serde_json::to_value(view).map_err(|error| ApiError::failed(error.to_string()))
}

/// `panel.action {panel, action, row, typed}`. The new view reaches the page
/// as a `panel` event, like a change made elsewhere.
fn panel_action(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let panel = relay_fluxer_bridge::relay_host::dispatch::param_str(params, "panel")?.to_owned();
    let guild = params.get("guild_id").and_then(Value::as_str);
    let view = match panel.as_str() {
        updates::PANEL => updates::action(core, params)?,
        storage::PANEL => storage::action(&core.repaint_context().clone(), params)?,
        uploads::PANEL => {
            let community = community_of(core, params);
            uploads::action(core, community.as_deref(), params)?
        }
        chat_features::PANEL => {
            let community = community_of(core, params);
            chat_features::action(core, community.as_deref(), params)?
        }
        backups::PANEL => {
            let community = community_of(core, params);
            backups::action(core, community.as_deref(), params)?
        }
        hosting::PANEL => {
            let community = community_of(core, params);
            hosting::action(core, community.as_deref(), params)?
        }
        hosts::PANEL => {
            let community = community_of(core, params);
            hosts::action(core, community.as_deref(), params)?
        }
        discord::PANEL => {
            let community = community_of(core, params);
            discord::action(core, community.as_deref(), params)?
        }
        account::PANEL => {
            let community = community_of(core, params);
            account::action(core, community.as_deref(), params)?
        }
        "this_pc" => panels::this_pc_action(params)?,
        "desktop" => {
            let community = community_of(core, params);
            panels::desktop_action(core, community.as_deref(), params)?
        }
        _ => {
            // Panels with buttons are not built yet; reading checks the name.
            let community = community_of(core, params);
            panels::get(core, &panel, community.as_deref())?;
            return Err(ApiError::field("action", "This button is not available in this version of Relay yet."));
        }
    };
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", panels::event(&panel, guild, &view)).to_json());
    Ok(json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_signs_in_with_the_open_login_unless_the_person_logged_out() {
        let open = [("alex", "https://people.example", false), ("Alex", "https://one.example", true)];
        assert_eq!(page_login(false, open.into_iter()).as_deref(), Some("Alex@https://one.example"));
        assert_eq!(page_login(false, open.into_iter().take(1)).as_deref(), Some("alex@https://people.example"));
        assert_eq!(page_login(true, open.into_iter()), None);
        assert_eq!(page_login(false, std::iter::empty()), None);
    }

    #[test]
    fn the_settings_are_about_the_community_on_screen_until_another_is_chosen() {
        let about = || STATE.with(|state| state.borrow().selected_url.clone());
        let choose = |url: &str| STATE.with(|state| {
            let mut state = state.borrow_mut();
            (state.selected_url, state.chosen) = (Some(url.into()), true);
        });
        // Chosen before any page was opened over a community.
        choose("https://two.example");
        for _ in 0..2 {
            seen_on_screen("one", "https://one.example");
            assert_eq!(about().as_deref(), Some("https://two.example"));
        }
        seen_on_screen("three", "https://three.example");
        assert_eq!(about().as_deref(), Some("https://three.example"));
        seen_on_screen("one", "https://one.example");
        assert_eq!(about().as_deref(), Some("https://one.example"));
    }

    #[test]
    fn every_registered_name_is_a_catalogued_relay_only_method() {
        // `register` panics on a name that is not in the catalogue.
        let d = dispatcher();
        for name in ["e2ee.status", "e2ee.device.reset", "protection.set", "communities.switch", "panel.get", "panel.input"] {
            assert!(d.has(name), "{name}");
            assert_eq!(methods::owner(name), Some(Owner::RelayOnly));
        }
        // Methods other threads own are left to them.
        assert_ne!(methods::owner("call.join"), Some(Owner::RelayOnly));
        assert!(d.has("audio.settings.save") && d.has("video.settings.patch"));
        assert!(d.has("squads.add") && d.has("panel.input") && d.has("panel.action"));
        assert!(d.has("flow.open") && d.has("flow.close"));
        assert!(d.has("sounds.import") && d.has("audio.ptt_key.set"));
        // access.check answers later, outside the dispatcher (relay_only_access.rs).
        let missing: Vec<&str> = d.missing().into_iter().filter(|m| *m != access::METHOD && methods::owner(m) == Some(Owner::RelayOnly)).collect();
        assert!(missing.is_empty(), "every catalogued method has a handler, missing: {missing:?}");
    }
}
