//! Gateway events from two snapshots of one community.
//!
//! Relay's server only says "something changed" and the client fetches a new
//! bootstrap. The bridge keeps the previous one and sends the client what
//! differs, by comparing the Fluxer objects both snapshots give.
use super::caps::Capabilities;
use super::model;
use super::view::CommunityView;
use crate::{Dispatch, Ids};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn by_id(list: Vec<Value>, key: impl Fn(&Value) -> &Value) -> BTreeMap<String, Value> {
    list.into_iter()
        .filter_map(|value| Some((key(&value).as_str()?.to_owned(), value)))
        .collect()
}

fn members(ids: &mut dyn Ids, view: &CommunityView) -> BTreeMap<String, Value> {
    let list = view
        .bootstrap
        .members
        .iter()
        .map(|user| model::member(ids, view, user))
        .collect();
    by_id(list, |m| &m["user"]["id"])
}

/// Events that turn `old` into `new`, in an order the client can apply:
/// guild, roles, channels (categories first), members, expressions.
pub fn diff(ids: &mut dyn Ids, old: &CommunityView, new: &CommunityView) -> Vec<Dispatch> {
    let old_caps = Capabilities::of(old.bootstrap);
    let new_caps = Capabilities::of(new.bootstrap);
    let guild = new.guild_id(ids);
    let mut out = Vec::new();

    let before = model::properties(ids, old, &old_caps);
    let after = model::properties(ids, new, &new_caps);
    if before != after {
        out.push(Dispatch {
            event: "GUILD_UPDATE",
            data: after,
        });
    }

    let old_roles = by_id(model::roles(ids, old, &old_caps), |r| &r["id"]);
    let new_roles = by_id(model::roles(ids, new, &new_caps), |r| &r["id"]);
    for (id, role) in &new_roles {
        match old_roles.get(id) {
            None => out.push(Dispatch {
                event: "GUILD_ROLE_CREATE",
                data: json!({"guild_id": guild, "role": role}),
            }),
            Some(previous) if previous != role => out.push(Dispatch {
                event: "GUILD_ROLE_UPDATE",
                data: json!({"guild_id": guild, "role": role}),
            }),
            _ => {}
        }
    }
    for id in old_roles.keys().filter(|id| !new_roles.contains_key(*id)) {
        out.push(Dispatch {
            event: "GUILD_ROLE_DELETE",
            data: json!({"guild_id": guild, "role_id": id}),
        });
    }

    let old_channels = by_id(model::channels(ids, old, &old_caps), |c| &c["id"]);
    let new_list = model::channels(ids, new, &new_caps);
    let new_channels = by_id(new_list.clone(), |c| &c["id"]);
    for channel in &new_list {
        let id = channel["id"].as_str().unwrap_or_default();
        match old_channels.get(id) {
            None => out.push(Dispatch {
                event: "CHANNEL_CREATE",
                data: channel.clone(),
            }),
            Some(previous) if previous != channel => out.push(Dispatch {
                event: "CHANNEL_UPDATE",
                data: channel.clone(),
            }),
            _ => {}
        }
    }
    for (id, channel) in &old_channels {
        if !new_channels.contains_key(id) {
            out.push(Dispatch {
                event: "CHANNEL_DELETE",
                data: json!({"id": id, "type": channel["type"], "guild_id": guild}),
            });
        }
    }

    let old_members = members(ids, old);
    let new_members = members(ids, new);
    for (id, member) in &new_members {
        let mut data = member.clone();
        data["guild_id"] = json!(guild);
        match old_members.get(id) {
            None => out.push(Dispatch {
                event: "GUILD_MEMBER_ADD",
                data,
            }),
            Some(previous) if previous != member => out.push(Dispatch {
                event: "GUILD_MEMBER_UPDATE",
                data,
            }),
            _ => {}
        }
    }
    for (id, member) in &old_members {
        if !new_members.contains_key(id) {
            out.push(Dispatch {
                event: "GUILD_MEMBER_REMOVE",
                data: json!({"guild_id": guild, "user": member["user"]}),
            });
        }
    }

    let emojis = (model::emojis(ids, old), model::emojis(ids, new));
    if emojis.0 != emojis.1 {
        out.push(Dispatch {
            event: "GUILD_EMOJIS_UPDATE",
            data: json!({"guild_id": guild, "emojis": emojis.1}),
        });
    }
    let stickers = (model::stickers(ids, old), model::stickers(ids, new));
    if stickers.0 != stickers.1 {
        out.push(Dispatch {
            event: "GUILD_STICKERS_UPDATE",
            data: json!({"guild_id": guild, "stickers": stickers.1}),
        });
    }
    out
}

/// The fields this area fills in a READY or GUILD_CREATE/GUILD_SYNC guild
/// that the foundation built: admin `properties`, `roles`, member `roles`,
/// channel `permission_overwrites` and types, emojis and stickers.
pub fn fill_guild(ids: &mut dyn Ids, view: &CommunityView, guild: &mut Value) {
    let caps = Capabilities::of(view.bootstrap);
    let properties = model::properties(ids, view, &caps);
    match guild.get_mut("properties").and_then(Value::as_object_mut) {
        Some(existing) => {
            for (key, value) in properties.as_object().into_iter().flatten() {
                existing.insert(key.clone(), value.clone());
            }
        }
        None => guild["properties"] = properties,
    }
    guild["id"] = json!(view.guild_id(ids));
    guild["roles"] = json!(model::roles(ids, view, &caps));
    // Replace the foundation's channels this area knows (types, parents,
    // overwrites), add categories, keep any other channel untouched.
    let mine = model::channels(ids, view, &caps);
    let mut merged: Vec<Value> = guild["channels"].as_array().cloned().unwrap_or_default();
    // A voice channel's text chat is part of the voice channel in Fluxer, so
    // Relay's companion channel is not listed on its own.
    let companions: Vec<Value> = view
        .bootstrap
        .channels
        .iter()
        .filter(|c| c.voice_parent_id.is_some())
        .map(|c| json!(view.channel_id(ids, &c.id)))
        .collect();
    merged.retain(|c| !companions.contains(&c["id"]));
    for channel in mine {
        match merged.iter_mut().find(|c| c["id"] == channel["id"]) {
            Some(existing) => {
                for (key, value) in channel.as_object().into_iter().flatten() {
                    existing[key.as_str()] = value.clone();
                }
            }
            None => merged.push(channel),
        }
    }
    let guild_id = view.guild_id(ids);
    for channel in &mut merged {
        // Without guild_id the client computes no permissions for a channel.
        channel["guild_id"] = json!(guild_id);
    }
    guild["channels"] = json!(merged);
    guild["emojis"] = json!(model::emojis(ids, view));
    guild["stickers"] = json!(model::stickers(ids, view));
    if let Some(members) = guild.get_mut("members").and_then(Value::as_array_mut) {
        for member in members {
            let id = member["user"]["id"].as_str().unwrap_or_default().to_owned();
            let Some(relay) = view.relay_user(ids, &id) else {
                continue;
            };
            if let Some(user) = view.member(&relay) {
                member["roles"] = json!(model::member_roles(ids, view, user));
                if relay == view.bootstrap.user.id {
                    member["mention_flags"] = json!(view.reply_mention);
                }
            }
        }
    }
}
