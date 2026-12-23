//! Direct messages and groups as Fluxer private channels.
//!
//! A Relay DM has no channel id: it is "the conversation with this person on
//! this server". It gets a `DmChannel` snowflake keyed `<server id>/<peer>`.
//! A Relay group is a Friends-service conversation of kind `group`; it gets a
//! `GroupDm` snowflake keyed by its channel id. People join a Relay group by
//! accepting an invitation, so a new group starts with only its owner and
//! waiting invitations are listed apart ([`invitations`]).

use super::{is_friends_service, user_key, users, View};
use crate::ids::Kind;
use crate::{Dispatch, Ids};
use relay_protocol::Bootstrap;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Fluxer's `ChannelTypes`.
pub const DM: u8 = 1;
pub const GROUP_DM: u8 = 3;

/// What a Fluxer private channel id stands for in Relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Private {
    Direct { server_id: String, peer_id: String },
    Group { channel_id: String },
}

pub fn resolve(ids: &dyn Ids, snowflake: &str) -> Option<Private> {
    if let Some(key) = ids.relay_id(Kind::DmChannel, snowflake) {
        let (server_id, peer_id) = key.split_once('/')?;
        return Some(Private::Direct {
            server_id: server_id.to_owned(),
            peer_id: peer_id.to_owned(),
        });
    }
    ids.relay_id(Kind::GroupDm, snowflake)
        .map(|channel_id| Private::Group { channel_id })
}

/// The DM channel with `peer` on a server, as the client expects it.
pub fn direct(ids: &mut dyn Ids, view: &View, server_id: &str, peer_id: &str) -> Option<Value> {
    let peer = view.member(server_id, peer_id)?;
    let key = user_key(server_id, peer_id);
    let opened = view
        .local
        .opened_dms
        .get(&key)
        .copied()
        .unwrap_or(view.now_ms);
    Some(json!({
        "id": ids.snowflake(Kind::DmChannel, &key, opened),
        "type": DM,
        "name": Value::Null,
        "icon": Value::Null,
        "owner_id": Value::Null,
        "last_message_id": Value::Null,
        "recipients": [users::partial(ids, view, server_id, peer)],
    }))
}

/// The DMs to list: every conversation a server reports a read state for,
/// and every one the person opened here, unless the person closed it and
/// nothing new arrived since.
pub fn direct_keys(view: &View) -> Vec<(String, String)> {
    let mut keys = BTreeSet::new();
    for server in view.ordered() {
        for state in &server.read_states {
            let Some(peer) = &state.peer_id else { continue };
            let key = user_key(&server.server_id, peer);
            if state.unread_count > 0 || !view.local.closed_dms.contains(&key) {
                keys.insert((server.server_id.clone(), peer.clone()));
            }
        }
    }
    for key in view.local.opened_dms.keys() {
        if view.local.closed_dms.contains(key) {
            continue;
        }
        if let Some((server, peer)) = key.split_once('/') {
            keys.insert((server.to_owned(), peer.to_owned()));
        }
    }
    keys.into_iter()
        .filter(|(server, peer)| {
            view.server(server).is_some_and(|b| b.user.id != *peer)
                && view.member(server, peer).is_some()
        })
        .collect()
}

/// Opens the direct conversation of every live private call. The page shows a
/// call only in its conversation, so without one a call from somebody we never
/// wrote with would ring unseen. True when `local` changed.
pub fn open_called(view: &View, local: &mut super::Local) -> bool {
    let mut changed = false;
    for server in view.ordered() {
        let now = crate::voice::calls::server_now(server, view.now_ms / 1000);
        for call in &server.social.calls {
            if !crate::voice::calls::live(call, now) {
                continue;
            }
            let peer = crate::voice::peer(call, &server.user.id);
            let key = user_key(&server.server_id, peer);
            changed |= local.closed_dms.remove(&key);
            local.opened_dms.entry(key).or_insert_with(|| {
                changed = true;
                view.now_ms
            });
        }
    }
    changed
}

/// A Friends-service group as a `GROUP_DM` channel. Only accepted members
/// are recipients.
pub fn group(ids: &mut dyn Ids, view: &View, channel_id: &str) -> Option<Value> {
    let server = view.friends_service()?;
    let info = server
        .conversations
        .iter()
        .find(|c| c.channel_id == channel_id && c.kind == "group" && !c.archived)?;
    // A group with its own call room is a pair's private-call room, not a
    // group the person made: the voice area shows it as a call in the DM.
    if server
        .conversations
        .iter()
        .any(|c| c.kind == "group_voice" && c.parent_id.as_deref() == Some(channel_id))
    {
        return None;
    }
    let me = &server.user.id;
    if &info.owner_id != me && !info.member_ids.iter().any(|m| m == me) {
        return None;
    }
    let name = server
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let mut recipients = Vec::new();
    for member in info.member_ids.iter().filter(|m| *m != me) {
        if let Some(user) = view.member(&server.server_id, member) {
            recipients.push(users::partial(ids, view, &server.server_id, user));
        }
    }
    Some(json!({
        "id": ids.snowflake(Kind::GroupDm, channel_id, view.now_ms),
        "type": GROUP_DM,
        "name": name,
        "icon": Value::Null,
        "owner_id": view.user_id(ids, &server.server_id, &info.owner_id),
        "last_message_id": Value::Null,
        "recipients": recipients,
    }))
}

/// `READY.private_channels`: DMs, then groups.
pub fn list(ids: &mut dyn Ids, view: &View) -> Vec<Value> {
    let mut out: Vec<Value> = direct_keys(view)
        .into_iter()
        .filter_map(|(server, peer)| direct(ids, view, &server, &peer))
        .collect();
    if let Some(server) = view.friends_service() {
        for info in &server.conversations {
            if let Some(channel) = group(ids, view, &info.channel_id) {
                out.push(channel);
            }
        }
    }
    out
}

/// Waiting invitations into groups, for the Relay screen that lets the
/// person accept or decline (Fluxer has no such screen).
pub fn invitations(ids: &mut dyn Ids, view: &View) -> Vec<Value> {
    let Some(server) = view.friends_service() else {
        return Vec::new();
    };
    server
        .group_invitations
        .iter()
        .map(|invite| {
            let inviter = view
                .member(&server.server_id, &invite.inviter_id)
                .map(|u| users::partial(ids, view, &server.server_id, u))
                .unwrap_or(Value::Null);
            json!({
                "channel_id": ids.snowflake(Kind::GroupDm, &invite.channel_id, view.now_ms),
                "name": invite.name,
                "inviter": inviter,
            })
        })
        .collect()
}

/// Gateway events that turn the client's `old` private channels into `new`.
pub fn diff(old: &[Value], new: &[Value]) -> Vec<Dispatch> {
    let by_id = |list: &[Value]| -> BTreeMap<String, Value> {
        list.iter()
            .filter_map(|c| Some((c["id"].as_str()?.to_owned(), c.clone())))
            .collect()
    };
    let (old, new) = (by_id(old), by_id(new));
    let mut out = Vec::new();
    for (id, channel) in &old {
        if !new.contains_key(id) {
            out.push(Dispatch {
                event: "CHANNEL_DELETE",
                data: json!({ "id": id, "type": channel["type"] }),
            });
        }
    }
    for (id, channel) in &new {
        let Some(before) = old.get(id) else {
            out.push(Dispatch {
                event: "CHANNEL_CREATE",
                data: channel.clone(),
            });
            continue;
        };
        if before["name"] != channel["name"] || before["owner_id"] != channel["owner_id"] {
            let mut data = channel.clone();
            // The newest message is told by the messaging area. Sent as
            // unknown here, it would make the client forget it.
            if let Some(fields) = data.as_object_mut() {
                fields.remove("last_message_id");
            }
            out.push(Dispatch {
                event: "CHANNEL_UPDATE",
                data,
            });
        }
        let people = |c: &Value| -> BTreeMap<String, Value> {
            c["recipients"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|u| Some((u["id"].as_str()?.to_owned(), u.clone())))
                .collect()
        };
        let (was, now) = (people(before), people(channel));
        for (user_id, user) in &was {
            if !now.contains_key(user_id) {
                out.push(Dispatch {
                    event: "CHANNEL_RECIPIENT_REMOVE",
                    data: json!({ "channel_id": id, "user": user }),
                });
            }
        }
        for (user_id, user) in &now {
            if !was.contains_key(user_id) {
                out.push(Dispatch {
                    event: "CHANNEL_RECIPIENT_ADD",
                    data: json!({ "channel_id": id, "user": user }),
                });
            }
        }
    }
    out
}

/// Whether a channel is a group the page knows as a `GROUP_DM`. Only groups of
/// the Friends service are: a community's own groups are channels of its guild.
pub fn is_group(server: &Bootstrap, channel_id: &str) -> bool {
    is_friends_service(server)
        && server
            .conversations
            .iter()
            .any(|c| c.channel_id == channel_id && c.kind == "group")
}

/// Is this server the one groups live on? Groups exist only there.
pub fn hosts_groups(view: &View, server_id: &str) -> bool {
    view.server(server_id).is_some_and(is_friends_service)
}
