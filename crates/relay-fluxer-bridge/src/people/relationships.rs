//! Friends, friend requests and blocks.
//!
//! Relay has two sources: account-wide friends on the Friends service and,
//! on community servers with `social-v1`, friends inside that community. The
//! Fluxer list holds both; every row remembers its server, so an accept,
//! removal or block goes back to the same server. Within one server Relay's
//! order of precedence is kept: blocked, friend, incoming, outgoing.

use super::{has_social, is_friends_service, users, View};
use crate::{Dispatch, Ids};
use relay_protocol::Bootstrap;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Fluxer's `RelationshipTypes`.
pub const FRIEND: u8 = 1;
pub const BLOCKED: u8 = 2;
pub const INCOMING: u8 = 3;
pub const OUTGOING: u8 = 4;

/// One relationship with the Relay server it lives on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub server_id: String,
    pub user_id: String,
    pub kind: u8,
}

/// The type of the relationship with `peer` on one server, if any.
pub fn kind_on(bootstrap: &Bootstrap, peer: &str) -> Option<u8> {
    let social = &bootstrap.social;
    let has = |list: &Vec<String>| list.iter().any(|id| id == peer);
    if has(&social.blocked) {
        Some(BLOCKED)
    } else if has(&social.friends) {
        Some(FRIEND)
    } else if has(&social.incoming) {
        Some(INCOMING)
    } else if has(&social.outgoing) {
        Some(OUTGOING)
    } else {
        None
    }
}

/// Every relationship, Friends service first. A community's relationships
/// are read only from servers that have `social-v1`, as the Windows app does.
pub fn entries(view: &View) -> Vec<Entry> {
    let mut out = Vec::new();
    for server in view.ordered() {
        if !is_friends_service(server) && !has_social(server) {
            continue;
        }
        let social = &server.social;
        let mut seen = std::collections::HashSet::new();
        for peer in social
            .blocked
            .iter()
            .chain(&social.friends)
            .chain(&social.incoming)
            .chain(&social.outgoing)
        {
            if peer == &server.user.id || !seen.insert(peer.clone()) {
                continue;
            }
            if let Some(kind) = kind_on(server, peer) {
                out.push(Entry {
                    server_id: server.server_id.clone(),
                    user_id: peer.clone(),
                    kind,
                });
            }
        }
    }
    out
}

/// `READY.relationships`: `RelationshipResponse` rows. A person the server
/// does not describe (no member row) is left out rather than shown nameless.
pub fn list(ids: &mut dyn Ids, view: &View) -> Vec<Value> {
    let mut out = Vec::new();
    for entry in entries(view) {
        let Some(user) = view.member(&entry.server_id, &entry.user_id) else {
            continue;
        };
        let user = users::partial(ids, view, &entry.server_id, user);
        let id = user["id"].as_str().unwrap_or_default().to_owned();
        let since = view.local.since.get(&id).copied().unwrap_or(view.now_ms);
        out.push(json!({
            "id": id,
            "type": entry.kind,
            "user": user,
            "since": super::iso(since),
            "nickname": view.local.nicknames.get(&id),
        }));
    }
    out
}

/// Keep the first-seen time of every listed relationship and forget the
/// ones that ended. Returns true when the local file changed.
pub fn remember_since(local: &mut super::Local, list: &[Value], now_ms: u64) -> bool {
    let ids: std::collections::BTreeSet<&str> =
        list.iter().filter_map(|r| r["id"].as_str()).collect();
    let before = local.since.len();
    local.since.retain(|id, _| ids.contains(id.as_str()));
    let mut changed = local.since.len() != before;
    for id in ids {
        if !local.since.contains_key(id) {
            local.since.insert(id.to_owned(), now_ms);
            changed = true;
        }
    }
    changed
}

/// Gateway events that turn the client's `old` list into `new`.
pub fn diff(old: &[Value], new: &[Value]) -> Vec<Dispatch> {
    let by_id = |list: &[Value]| -> BTreeMap<String, Value> {
        list.iter()
            .filter_map(|r| Some((r["id"].as_str()?.to_owned(), r.clone())))
            .collect()
    };
    let (old, new) = (by_id(old), by_id(new));
    let mut out = Vec::new();
    for (id, row) in &old {
        if !new.contains_key(id) {
            out.push(Dispatch {
                event: "RELATIONSHIP_REMOVE",
                data: json!({ "id": id, "type": row["type"] }),
            });
        }
    }
    for (id, row) in &new {
        match old.get(id) {
            None => out.push(Dispatch {
                event: "RELATIONSHIP_ADD",
                data: row.clone(),
            }),
            Some(before)
                if before["type"] != row["type"]
                    || before["nickname"] != row["nickname"]
                    || before["user"] != row["user"] =>
            {
                out.push(Dispatch {
                    event: "RELATIONSHIP_UPDATE",
                    data: row.clone(),
                })
            }
            Some(_) => {}
        }
    }
    out
}
