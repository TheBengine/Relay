//! Friends, friend requests and blocks.
//!
//! Relay has two sources: account-wide friends on the Friends service and,
//! on community servers with `social-v1`, friends inside that community. The
//! Fluxer list holds both; every row remembers its server, so an accept,
//! removal or block goes back to the same server. Within one server Relay's
//! order of precedence is kept: blocked, friend, incoming, outgoing.

use super::{has_social, is_friends_service, users, View};
use crate::{ids::Kind, Dispatch, Ids};
use relay_protocol::Bootstrap;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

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
/// ones that ended. A server that has not connected yet says nothing about
/// its relationships, so theirs are kept. Returns true when the local file
/// changed.
pub fn remember_since(
    ids: &dyn Ids,
    view: &View,
    local: &mut super::Local,
    list: &[Value],
) -> bool {
    let listed: BTreeSet<&str> = list.iter().filter_map(|r| r["id"].as_str()).collect();
    let before = local.since.len();
    local.since.retain(|id, _| {
        listed.contains(id.as_str())
            || ids
                .relay_id(Kind::User, id)
                .and_then(|key| Some(key.split_once('/')?.0.to_owned()))
                .is_some_and(|server| view.server(&server).is_none())
    });
    let mut changed = local.since.len() != before;
    for id in listed {
        if !local.since.contains_key(id) {
            local.since.insert(id.to_owned(), view.now_ms);
            changed = true;
        }
    }
    changed
}

/// Relay server id to Relay user id to the kind of relationship the person
/// was last told of. Kept on this PC, so a restart does not tell it again.
pub type Told = BTreeMap<String, BTreeMap<String, u8>>;

/// The relationships of a server this PC has not met before are no news.
pub fn meet_servers(view: &View, told: &mut Told) {
    for server in view.ordered() {
        if (is_friends_service(server) || has_social(server))
            && !told.contains_key(&server.server_id)
        {
            told.insert(
                server.server_id.clone(),
                kinds(view, &server.server_id, None),
            );
        }
    }
}

/// The Fluxer ids of the people with a new friend request or friendship to
/// tell of. `told` is brought up to date, so each is returned only once.
/// Accepting a request oneself is no news.
pub fn news(ids: &mut dyn Ids, view: &View, told: &mut Told) -> BTreeSet<String> {
    meet_servers(view, told);
    let mut out = BTreeSet::new();
    for (server_id, before) in told.iter_mut() {
        // Not connected now: what was told stays.
        if view.server(server_id).is_none() {
            continue;
        }
        let now = kinds(view, server_id, Some(before));
        for (peer, kind) in &now {
            if matches!(*kind, FRIEND | INCOMING)
                && matches!(before.get(peer), None | Some(&OUTGOING))
            {
                out.insert(view.user_id(ids, server_id, peer));
            }
        }
        *before = now;
    }
    out
}

/// Everybody's kind on one server. A person the server does not describe
/// just now is not listed to the page, so they stay as in `before`.
fn kinds(
    view: &View,
    server_id: &str,
    before: Option<&BTreeMap<String, u8>>,
) -> BTreeMap<String, u8> {
    entries(view)
        .into_iter()
        .filter(|entry| entry.server_id == server_id)
        .filter_map(|entry| {
            let kind = match view.member(server_id, &entry.user_id) {
                Some(_) => entry.kind,
                None => *before?.get(&entry.user_id)?,
            };
            Some((entry.user_id, kind))
        })
        .collect()
}

/// Gateway events that turn the client's `old` list into `new`. The window
/// shows a notification for `RELATIONSHIP_ADD` only, so that one is kept for
/// [`news`]: a server that connects late brings friends the person has had
/// for long.
pub fn diff(old: &[Value], new: &[Value], news: &BTreeSet<String>) -> Vec<Dispatch> {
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
        let changed = old.get(id).is_none_or(|before| {
            before["type"] != row["type"]
                || before["nickname"] != row["nickname"]
                || before["user"] != row["user"]
        });
        let event = if news.contains(id) {
            "RELATIONSHIP_ADD"
        } else if changed {
            "RELATIONSHIP_UPDATE"
        } else {
            continue;
        };
        out.push(Dispatch {
            event,
            data: row.clone(),
        });
    }
    out
}
