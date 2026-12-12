//! `access.check` (R51): what one person can do in one channel, and why, shown
//! in Fluxer's channel permissions tab (patch 006). The answer is the server's
//! own `GET /api/channels/{id}/access/{user}`, put into sentences by the same
//! `access_check::explain` as the classic window. Ids are Fluxer's snowflakes.
//!
//! The server answers later, so the call is answered from `on_update` (or by
//! the 30 s limit in `tick`) instead of through the dispatcher.

use super::super::Core;
use crate::app::admin_ui::access_check;
use crate::network::{AdminMethod, Command, Update};
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_fluxer_bridge::world::Scope;
use relay_protocol::channel_access::EffectiveChannelAccess;
use relay_protocol::Bootstrap;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub(super) const METHOD: &str = "access.check";
const LIMIT: Duration = Duration::from_secs(30);

struct Asked {
    call: u32,
    since: Instant,
    /// Everything but the server's answer, ready to send.
    reply: Value,
    person: String,
    kind: String,
    roles: Vec<(String, String)>,
}

thread_local! {
    static PENDING: RefCell<HashMap<u64, Asked>> = RefCell::new(HashMap::new());
}

/// `access.check {channel_id, user_id?}`. Without `user_id` it answers at once
/// with the people to choose from.
pub(super) fn invoke(core: &mut Core, call: u32, params: &Value) {
    if let Err(error) = start(core, call, params) {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::Result { id: call, result: Err(error) }.to_json());
    }
}

fn start(core: &mut Core, call: u32, params: &Value) -> Result<(), ApiError> {
    let channel_sf = snowflake(params, "channel_id")?.ok_or_else(|| ApiError::field("channel_id", "Which channel?"))?;
    let (server_id, channel_id) = match core.ids().relay_id(channel_sf) {
        Some((Kind::Channel, key)) => split(key).ok_or_else(|| ApiError::field("channel_id", "Unknown channel."))?,
        _ => return Err(ApiError::field("channel_id", "Unknown channel.")),
    };
    let bootstrap = core
        .server(&server_id)
        .cloned()
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Relay is not signed in to this community."))?;
    let url = core
        .server_url(&server_id)
        .map(str::to_owned)
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Relay is not signed in to this community."))?;
    // A voice channel's text chat uses its voice channel's rules; the server
    // answers for it all the same.
    let channel = bootstrap
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .ok_or_else(|| ApiError::field("channel_id", "Unknown channel."))?;
    let people = people(core, &bootstrap);
    let mut reply = json!({
        "channel": access_check::channel_label(channel),
        "people": people,
        "result": null,
    });
    let Some(user_sf) = snowflake(params, "user_id")? else {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::Result { id: call, result: Ok(reply) }.to_json());
        return Ok(());
    };
    let user_id = match core.ids().relay_id(user_sf) {
        Some((Kind::User, key)) if key == relay_fluxer_bridge::world::OWN_USER_KEY => bootstrap.user.id.clone(),
        Some((Kind::User, key)) => match split(key) {
            Some((server, user)) if server == server_id => user,
            _ => return Err(ApiError::field("user_id", "This person is not in this community.")),
        },
        _ => return Err(ApiError::field("user_id", "Unknown person.")),
    };
    let person = bootstrap
        .members
        .iter()
        .find(|m| m.id == user_id)
        .map(|m| m.username.clone())
        .ok_or_else(|| ApiError::field("user_id", "This person is not in this community."))?;
    reply["user_id"] = json!(user_sf.to_string());
    let request_id = core.request_id();
    let command = Command::Admin {
        origin: super::origin_of(&bootstrap, &url),
        method: AdminMethod::Get,
        path: access_check::request_path(&channel_id, &user_id),
        body: Value::Null,
        request_id,
    };
    core.on_server(&server_id, command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })?;
    let asked = Asked {
        call,
        since: Instant::now(),
        reply,
        person,
        kind: channel.kind.clone(),
        roles: bootstrap.roles.iter().map(|r| (r.id.clone(), r.name.clone())).collect(),
    };
    PENDING.with(|pending| pending.borrow_mut().insert(request_id, asked));
    Ok(())
}

fn snowflake(params: &Value, field: &str) -> Result<Option<u64>, ApiError> {
    match params.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => text.parse().map(Some).map_err(|_| ApiError::field(field, "Expected an id.")),
        Some(_) => Err(ApiError::field(field, "Expected an id.")),
    }
}

/// `server/rest` keys of the id map.
fn split(key: &str) -> Option<(String, String)> {
    let (server, rest) = key.split_once('/')?;
    Some((server.to_owned(), rest.to_owned()))
}

/// Members as Fluxer knows them, sorted by name.
fn people(core: &mut Core, bootstrap: &Bootstrap) -> Vec<Value> {
    let now_ms = core.now_ms();
    let scope = Scope { server_id: &bootstrap.server_id, own_user_id: &bootstrap.user.id, now_ms };
    let mut people: Vec<(String, String)> = bootstrap
        .members
        .iter()
        .map(|m| (scope.user_id(core.ids(), &m.id), m.username.clone()))
        .collect();
    people.sort_by_key(|(_, name)| name.to_lowercase());
    people.into_iter().map(|(id, name)| json!({ "id": id, "name": name })).collect()
}

fn answer(asked: Asked, data: Result<&Value, &str>) -> Outgoing {
    let result = match data {
        Ok(data) => match serde_json::from_value::<EffectiveChannelAccess>(data.clone()) {
            Ok(access) => {
                let roles = asked.roles;
                let role_name = move |id: &str| roles.iter().find(|(r, _)| r == id).map(|(_, name)| name.clone());
                let text = access_check::explain(&access, &asked.person, &role_name);
                let lines: Vec<Value> = text
                    .lines
                    .iter()
                    .filter(|line| access_check::relevant(&asked.kind, line.bit))
                    .map(|line| json!({ "label": line.label, "allowed": line.allowed, "why": line.why }))
                    .collect();
                let mut notes: Vec<&str> = text.note.into_iter().collect();
                notes.push(access_check::LIMITS_NOTE);
                let mut reply = asked.reply;
                reply["result"] = json!({ "headline": text.headline, "lines": lines, "notes": notes });
                Ok(reply)
            }
            Err(_) => Err(ApiError::failed("The server's answer could not be read. This server may be older than this copy of Relay.")),
        },
        Err(error) => Err(ApiError::failed(error)),
    };
    Outgoing::Result { id: asked.call, result }
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let (request_id, data) = match update {
        Update::AdminResult { request_id, data } => (request_id, Ok(data)),
        Update::RequestFailed { request_id, error } => (request_id, Err(error.as_str())),
        _ => return,
    };
    if let Some(asked) = PENDING.with(|pending| pending.borrow_mut().remove(request_id)) {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &answer(asked, data).to_json());
    }
}

pub(super) fn tick(core: &mut Core) {
    let late: Vec<Asked> = PENDING.with(|pending| {
        let mut pending = pending.borrow_mut();
        let ids: Vec<u64> = pending.iter().filter(|(_, a)| a.since.elapsed() > LIMIT).map(|(id, _)| *id).collect();
        ids.into_iter().filter_map(|id| pending.remove(&id)).collect()
    });
    for asked in late {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &answer(asked, Err("The server did not answer in time. Try again.")).to_json());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_protocol::channel_access::{Access, Rule};

    fn asked(kind: &str) -> Asked {
        Asked {
            call: 7,
            since: Instant::now(),
            reply: json!({ "channel": "#general", "people": [], "result": null }),
            person: "alice".into(),
            kind: kind.into(),
            roles: vec![("r1".into(), "Crew".into())],
        }
    }

    #[test]
    fn answer_explains_the_servers_rule_and_keeps_only_lines_that_apply() {
        let access = EffectiveChannelAccess {
            channel_id: "c1".into(),
            user_id: "u1".into(),
            rules_from_channel_id: None,
            public: false,
            base_role: "member".into(),
            community_bits: 0,
            access: Access { rule: Rule::Roles { role_ids: vec!["r1".into()] }, granted: relay_protocol::PERMISSION_READ },
        };
        let data = serde_json::to_value(&access).unwrap();
        let out = answer(asked("text"), Ok(&data)).to_json();
        let result = &out["value"]["result"];
        assert!(result["headline"].as_str().unwrap().contains("Crew"));
        assert_eq!(result["lines"].as_array().unwrap().len(), 2, "text channels have no voice lines");
        assert_eq!(result["lines"][0]["allowed"], true);
        assert_eq!(result["lines"][1]["allowed"], false);
        assert_eq!(out["value"]["channel"], "#general");
        let voice = answer(asked("voice"), Ok(&data)).to_json();
        assert_eq!(voice["value"]["result"]["lines"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn failures_and_unreadable_answers_are_errors() {
        let out = answer(asked("text"), Err("Forbidden")).to_json();
        assert_eq!(out["ok"], false);
        assert_eq!(out["error"]["message"], "Forbidden");
        let out = answer(asked("text"), Ok(&json!({"nope": 1}))).to_json();
        assert_eq!(out["ok"], false);
        assert_eq!(split("srv/chan/x"), Some(("srv".into(), "chan/x".into())));
        assert_eq!(snowflake(&json!({"user_id": "12"}), "user_id").unwrap(), Some(12));
        assert!(snowflake(&json!({"user_id": 12}), "user_id").is_err());
    }
}
