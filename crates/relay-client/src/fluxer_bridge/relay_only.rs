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

#[path = "relay_only_account.rs"]
mod account;
#[path = "relay_only_backups.rs"]
mod backups;
#[path = "relay_only_chat_features.rs"]
mod chat_features;
#[path = "relay_only_discord.rs"]
mod discord;
#[path = "relay_only_flows.rs"]
mod flows;
#[path = "relay_only_friends.rs"]
mod friends;
#[path = "relay_only_hosting.rs"]
mod hosting;
#[path = "relay_only_hosts.rs"]
mod hosts;
#[path = "relay_only_panels.rs"]
mod panels;
#[path = "relay_only_settings.rs"]
mod settings;
#[path = "relay_only_sounds.rs"]
mod sounds;
#[path = "relay_only_squads.rs"]
mod squads;
#[path = "relay_only_storage.rs"]
mod storage;
#[path = "relay_only_updates.rs"]
mod updates;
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
    /// by server URL. None: the first signed-in one.
    selected_url: Option<String>,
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
        .register("e2ee.transfer.get", e2ee_transfer_get)
        .register("protection.get", protection_get)
        .register("protection.set", protection_set)
        .register("communities.list", communities_list)
        .register("communities.switch", communities_switch)
        .register("panel.get", panel_get)
        .register("panel.input", panel_input)
        .register("panel.action", panel_action);
    settings::register(&mut d);
    squads::register(&mut d);
    sounds::register(&mut d);
    flows::register(&mut d);
    d
}

fn tick(core: &mut Core) {
    updates::tick(core);
    flows::tick(core);
    backups::tick(core);
    account::tick(core);
    sounds::tick(core);
    let wake = core.repaint_context().clone();
    if let Some(view) = storage::tick(&wake) {
        core.deliver(&Outgoing::event("panel", panels::event(storage::PANEL, None, &view)).to_json());
    }
}

/// Answers no route; a request from the page counts as the person being
/// there, which the automatic update restart waits for.
fn rest(_: &mut Core, _: &super::Request) -> Option<super::Outcome> {
    updates::note_input();
    None
}

fn invoke(core: &mut Core, id: u64, method: &str, params: &Value) -> bool {
    if methods::owner(method) != Some(Owner::RelayOnly) {
        return false;
    }
    updates::note_input();
    let reply = match u32::try_from(id) {
        Ok(id) => {
            let params = match params {
                Value::Null => json!({}),
                other => other.clone(),
            };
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
    core.deliver(&reply.to_json());
    true
}

fn on_update(core: &mut Core, update: &Update) {
    flows::on_update(core, update);
    updates::on_update(update);
    uploads::on_update(core, update);
    chat_features::on_update(core, update);
    backups::on_update(core, update);
    hosting::on_update(core, update);
    hosts::on_update(core, update);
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
            push(core, "e2ee");
            push(core, "connection");
        }
        _ => {}
    }
}

pub(super) fn push(core: &Core, topic: &str) {
    core.deliver(&Outgoing::event(topic, Value::Null).to_json());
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
fn e2ee_transfer_get(_: &mut Core, _: &Value) -> Result<Value, ApiError> {
    Ok(json!({
        "available": false,
        "unavailable_reason": "Moving history between your devices is not connected in this window yet. Use the classic Relay window for now.",
        "pending": false,
        "sending": false,
    }))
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
    Ok(e2ee::protection(&bootstrap.protection, None, is_owner(bootstrap), url))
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
        entry["connected"] = json!(signed_in.iter().any(|(_, u)| *u == url));
        entry["current"] = json!(url == current);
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
            }));
        }
    }
    Ok(json!({ "communities": list }))
}

fn communities_switch(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let url = relay_fluxer_bridge::relay_host::dispatch::param_str(params, "url")?;
    let known = core.servers().iter().any(|b| core.server_url(&b.server_id) == Some(url));
    if !known {
        return Err(ApiError::new(ErrorCode::NotSignedIn, "Relay is not signed in to that community in this window."));
    }
    STATE.with(|state| state.borrow_mut().selected_url = Some(url.to_owned()));
    push(core, "e2ee");
    push(core, "connection");
    Ok(json!({}))
}

// ---- panels -------------------------------------------------------------------

fn panel_get(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let panel = relay_fluxer_bridge::relay_host::dispatch::param_str(params, "panel")?.to_owned();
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
        discord::PANEL => discord::input(core, community.as_deref(), params)?,
        account::PANEL => account::input(core, community.as_deref(), params)?,
        _ => panels::input(core, &panel, community.as_deref(), params)?,
    };
    // Other open copies of this panel (another settings window) redraw.
    let guild = params.get("guild_id").and_then(Value::as_str);
    core.deliver(&Outgoing::event("panel", panels::event(&panel, guild, &view)).to_json());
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
        _ => {
            // Panels with buttons are not built yet; reading checks the name.
            let community = community_of(core, params);
            panels::get(core, &panel, community.as_deref())?;
            return Err(ApiError::field("action", "This button is not available in this version of Relay yet."));
        }
    };
    core.deliver(&Outgoing::event("panel", panels::event(&panel, guild, &view)).to_json());
    Ok(json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(d.missing().contains(&"access.check"), "the access check is not wired yet");
    }
}
