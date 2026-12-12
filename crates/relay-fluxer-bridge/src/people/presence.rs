//! Online status and custom status.
//!
//! Relay sets presence per server (`PUT /api/presence`); Fluxer has one
//! status per account. The bridge sends the person's choice to every server
//! that keeps presence and shows other people's presence from the server
//! that knows them. Relay's `away` is Fluxer's `idle`. Relay's rules stay:
//! custom text up to 128 characters, expiry within 30 days, and in a shared
//! group someone who is not a friend shows only a coarse state, never text.

use super::{has_social, is_friends_service, users, View};
use crate::{Dispatch, Ids};
use relay_protocol::{Bootstrap, UserPresence};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const MAX_TEXT_CHARS: usize = 128;
pub const MAX_EXPIRY_SECONDS: u64 = 30 * 86_400;

pub fn to_fluxer(status: &str) -> &'static str {
    match status {
        "online" => "online",
        "away" | "idle" => "idle",
        "dnd" => "dnd",
        "invisible" => "invisible",
        _ => "offline",
    }
}

/// Fluxer's status as Relay's. `offline` is not a status a person can pick in
/// Relay; Fluxer uses it to mean "appear offline", which is Relay's invisible.
pub fn to_relay(status: &str) -> Option<&'static str> {
    match status {
        "online" => Some("online"),
        "idle" => Some("away"),
        "dnd" => Some("dnd"),
        "invisible" | "offline" => Some("invisible"),
        _ => None,
    }
}

/// Fluxer's `CustomStatusResponse`, or null when there is no text.
pub fn custom_status(presence: &UserPresence) -> Value {
    if presence.text.trim().is_empty() {
        return Value::Null;
    }
    json!({
        "text": presence.text,
        "expires_at": presence.expires_at.map(|s| super::iso(s.saturating_mul(1_000))),
        "emoji_id": Value::Null,
        "emoji_name": Value::Null,
        "emoji_animated": false,
    })
}

/// Servers whose presence the person can set: the Friends service and
/// communities with `social-v1`.
pub fn keeps_presence(server: &Bootstrap) -> bool {
    is_friends_service(server) || has_social(server)
}

/// The person's own presence: the Friends service's if signed in there,
/// otherwise the first server that has one.
pub fn own<'a>(view: &View<'a>) -> Option<&'a UserPresence> {
    view.ordered()
        .into_iter()
        .find_map(|server| server.presence.iter().find(|p| p.user_id == server.user.id))
}

/// `READY.presences` and the state [`diff`] compares: one PresenceRecord per
/// Fluxer user, from the first server (Friends service first) that knows them.
pub fn list(ids: &mut dyn Ids, view: &View) -> Vec<Value> {
    let mut by_user: BTreeMap<String, Value> = BTreeMap::new();
    for server in view.ordered() {
        for presence in &server.presence {
            if presence.user_id == server.user.id {
                continue;
            }
            let Some(user) = view.member(&server.server_id, &presence.user_id) else {
                continue;
            };
            let user = users::partial(ids, view, &server.server_id, user);
            let id = user["id"].as_str().unwrap_or_default().to_owned();
            by_user.entry(id).or_insert_with(|| {
                json!({
                    "user": user,
                    "status": to_fluxer(&presence.status),
                    "afk": false,
                    "mobile": false,
                    "custom_status": custom_status(presence),
                })
            });
        }
        // Coarse state of people met only in a group: no text, ever.
        for coarse in &server.group_presence {
            if coarse.user_id == server.user.id {
                continue;
            }
            let Some(user) = view.member(&server.server_id, &coarse.user_id) else {
                continue;
            };
            let user = users::partial(ids, view, &server.server_id, user);
            let id = user["id"].as_str().unwrap_or_default().to_owned();
            by_user.entry(id).or_insert_with(|| {
                json!({
                    "user": user,
                    "status": to_fluxer(&coarse.status),
                    "afk": false,
                    "mobile": false,
                    "custom_status": Value::Null,
                })
            });
        }
    }
    by_user.into_values().collect()
}

/// `PRESENCE_UPDATE` for every person whose presence changed. Someone who
/// disappears from the list goes offline.
pub fn diff(old: &[Value], new: &[Value]) -> Vec<Dispatch> {
    let by_id = |list: &[Value]| -> BTreeMap<String, Value> {
        list.iter()
            .filter_map(|p| Some((p["user"]["id"].as_str()?.to_owned(), p.clone())))
            .collect()
    };
    let (old, new) = (by_id(old), by_id(new));
    let mut out = Vec::new();
    for (id, before) in &old {
        if !new.contains_key(id) && before["status"] != "offline" {
            out.push(Dispatch {
                event: "PRESENCE_UPDATE",
                data: json!({
                    "user": { "id": id },
                    "status": "offline",
                    "afk": false,
                    "mobile": false,
                    "custom_status": Value::Null,
                }),
            });
        }
    }
    for (id, now) in &new {
        if old.get(id) != Some(now) {
            out.push(Dispatch {
                event: "PRESENCE_UPDATE",
                data: now.clone(),
            });
        }
    }
    out
}

/// What the person asked for, in Relay's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub status: Option<String>,
    /// `None`: keep each server's current text. `Some((text, expires_at))`:
    /// set it; an empty text clears it.
    pub text: Option<(String, Option<u64>)>,
}

/// Read a gateway opcode 3 payload or a settings patch (`status`,
/// `custom_status`). `now_s` is Unix seconds.
pub fn wanted(data: &Value, now_s: u64) -> Result<Wanted, String> {
    let status = match data.get("status") {
        None | Some(Value::Null) => None,
        Some(Value::String(status)) => Some(
            to_relay(status)
                .ok_or_else(|| format!("Unknown status: {status}"))?
                .to_owned(),
        ),
        Some(_) => return Err("status must be text".into()),
    };
    let text = match data.get("custom_status") {
        None => None,
        Some(Value::Null) => Some((String::new(), None)),
        Some(custom) => {
            let text = custom
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            if text.chars().count() > MAX_TEXT_CHARS || text.chars().any(char::is_control) {
                return Err(format!(
                    "A custom status can be up to {MAX_TEXT_CHARS} characters"
                ));
            }
            let expires = match custom.get("expires_at").and_then(Value::as_str) {
                None => None,
                Some(at) => {
                    let seconds =
                        super::parse_iso(at).ok_or("expires_at must be an ISO 8601 time")? / 1_000;
                    if seconds <= now_s || seconds > now_s + MAX_EXPIRY_SECONDS {
                        return Err("A custom status can last at most 30 days".into());
                    }
                    Some(seconds)
                }
            };
            Some((text, expires))
        }
    };
    Ok(Wanted { status, text })
}

/// One `PUT /api/presence` body per server that keeps presence. Each server
/// keeps its own current values for whatever the person did not change.
pub fn bodies(view: &View, wanted: &Wanted) -> Vec<(String, UserPresence)> {
    view.ordered()
        .into_iter()
        .filter(|server| keeps_presence(server))
        .map(|server| {
            let current = server
                .presence
                .iter()
                .find(|p| p.user_id == server.user.id)
                .cloned()
                .unwrap_or_else(|| UserPresence {
                    status: "online".into(),
                    ..UserPresence::default()
                });
            let mut body = UserPresence {
                user_id: server.user.id.clone(),
                status: wanted.status.clone().unwrap_or(current.status),
                text: current.text,
                expires_at: current.expires_at,
                activity: None,
            };
            if let Some((text, expires)) = &wanted.text {
                body.text = text.clone();
                body.expires_at = if text.is_empty() { None } else { *expires };
            }
            (server.server_id.clone(), body)
        })
        .collect()
}
