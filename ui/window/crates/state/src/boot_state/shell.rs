// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/snapshot/{SnapshotSync,SnapshotReducer,SnapshotHydration}.ts

//! What the server told at the start, kept up to date for the next one.
//!
//! The source keeps rows of its own beside the stores. Here the stores are asked when it is written; only what they
//! cannot write back (settings, roles, emojis, ...) is followed in the last `READY`.

#[allow(unused_imports)] // a store's own method goes first
use crate::*;
use base::wire::{self, Field, When};
use base::Id;
use host::gateway::event::Ready;
use host::gateway::{on_event, Event};
use rustc_hash::FxHashSet;
use std::cell::RefCell;
use std::rc::Rc;

/// Of a community with more people only the ones that the last messages need are kept.
const MAX_MEMBERS_PER_GUILD: usize = 500;

thread_local! {
    static KEPT: RefCell<Option<Rc<Ready>>> = const { RefCell::new(None) };
}

pub(super) fn forget() {
    KEPT.take();
}

pub(super) fn adopt(ready: Rc<Ready>) {
    KEPT.replace(Some(ready));
}

fn change(change: impl FnOnce(&mut Ready)) {
    KEPT.with_borrow_mut(|kept| {
        if let Some(ready) = kept {
            change(Rc::make_mut(ready));
        }
    });
}

fn change_guild(guild_id: Id, edit: impl FnOnce(&mut wire::GuildReady)) {
    change(|ready| {
        if let Some(guild) = ready.guilds.iter_mut().find(|guild| guild.id == guild_id) {
            edit(guild);
        }
    });
}

/// The list, made when it was not there.
fn list<T>(field: &mut Field<Vec<T>>) -> &mut Vec<T> {
    if !matches!(field, Field::Is(_)) {
        *field = Field::Is(Vec::new());
    }
    match field {
        Field::Is(list) => list,
        _ => unreachable!("filled above"),
    }
}

/// Puts `item` in the place of the one that `same` finds, or at the end.
fn put<T>(all: &mut Vec<T>, item: T, same: impl Fn(&T) -> bool) {
    match all.iter_mut().find(|old| same(old)) {
        Some(old) => *old = item,
        None => all.push(item),
    }
}

fn follow(event: &Event) {
    match event {
        Event::Ready(data) => adopt(data.clone()),
        Event::AuthSessionChange(data) if data.new_auth_session_id_hash.is_present() => {
            change(|ready| ready.auth_session_id_hash = data.new_auth_session_id_hash.clone());
        }
        // An update holds only what changed.
        Event::UserSettingsUpdate(data) => change(|ready| {
            let merged = merged(ready.user_settings.value(), &**data);
            if let Some(merged) = merged {
                ready.user_settings = Field::Is(merged);
            }
        }),
        Event::UserGuildSettingsUpdate(data) => {
            change(|ready| put(list(&mut ready.user_guild_settings), (**data).clone(), |old| old.guild_id.value() == data.guild_id.value()));
        }
        Event::UserNoteUpdate(data) => change(|ready| {
            let mut notes = ready.notes.cloned().unwrap_or_default();
            match data.note.value().filter(|note| !note.is_empty()) {
                Some(note) => notes.insert(data.id, note.clone()),
                None => notes.remove(&data.id),
            };
            ready.notes = Field::Is(notes);
        }),
        Event::WebAuthnCredentialsUpdate(data) => change(|ready| ready.webauthn_credentials = Field::Is((**data).clone())),
        Event::GuildCreate(data) | Event::GuildSync(data) => {
            change(|ready| put(&mut ready.guilds, (**data).clone(), |old| old.id == data.id));
        }
        Event::GuildDelete(data) if data.unavailable => change_guild(data.id, |guild| {
            guild.unavailable = Field::Is(true);
            guild.unavailable_hidden = Field::Is(data.unavailable_hidden);
        }),
        Event::GuildDelete(data) => change(|ready| ready.guilds.retain(|guild| guild.id != data.id)),
        Event::GuildEmojisUpdate(data) => change_guild(data.guild_id, |guild| guild.emojis = Field::Is(data.emojis.clone())),
        Event::GuildStickersUpdate(data) => change_guild(data.guild_id, |guild| guild.stickers = Field::Is(data.stickers.clone())),
        Event::GuildRoleCreate(data) | Event::GuildRoleUpdate(data) => {
            change_guild(data.guild_id, |guild| put(list(&mut guild.roles), data.role.clone(), |old| old.id == data.role.id));
        }
        Event::GuildRoleUpdateBulk(data) => change_guild(data.guild_id, |guild| {
            for role in &data.roles {
                put(list(&mut guild.roles), role.clone(), |old| old.id == role.id);
            }
        }),
        Event::GuildRoleDelete(data) => {
            change_guild(data.guild_id, |guild| list(&mut guild.roles).retain(|role| role.id != data.role_id));
        }
        Event::RelationshipAdd(data) | Event::RelationshipUpdate(data) => {
            change(|ready| put(list(&mut ready.relationships), (**data).clone(), |old| old.id == data.id));
        }
        Event::RelationshipRemove(data) => change(|ready| list(&mut ready.relationships).retain(|old| old.id != data.id)),
        Event::FavoriteMemeCreate(data) | Event::FavoriteMemeUpdate(data) => {
            change(|ready| put(list(&mut ready.favorite_memes), (**data).clone(), |old| old.id == data.id));
        }
        Event::FavoriteMemeDelete(data) => change(|ready| list(&mut ready.favorite_memes).retain(|old| old.id != data.id)),
        _ => {}
    }
}

/// The keys of `update` over those of `old`.
fn merged<T: serde::Serialize + serde::de::DeserializeOwned>(old: Option<&T>, update: &T) -> Option<T> {
    let mut all = match old {
        Some(old) => serde_json::to_value(old).ok()?,
        None => serde_json::json!({}),
    };
    let update = serde_json::to_value(update).ok()?;
    all.as_object_mut()?.extend(update.as_object()?.clone());
    serde_json::from_value(all).ok()
}

/// The last message is known better by the read states than by the channel.
fn channel_wire(channel: &Channel) -> wire::Channel {
    let newest = read_states().last_message_id(channel.id).max(channel.last_message_id);
    wire::Channel { last_message_id: newest.into(), ..channel.to_wire() }
}

fn guild_wire(kept: &wire::GuildReady, needed: &FxHashSet<(Id, Id)>) -> wire::GuildReady {
    let id = kept.id;
    if kept.unavailable.or(false) {
        return kept.clone();
    }
    let (threads, channels): (Vec<_>, Vec<_>) = channels().get_guild_channels(id).iter().cloned().partition(|channel| channel.is_thread());
    let counts = guild_count().get_counts(id);
    let me = users().current_user_id();
    let everybody = guild_members().get_members(id);
    let few = everybody.len() <= MAX_MEMBERS_PER_GUILD;
    let is_kept = |user_id: Id| few || Some(user_id) == me || needed.contains(&(id, user_id));
    wire::GuildReady {
        properties: guilds().get_guild(id).map_or_else(|| kept.properties.clone(), |guild| guild.to_wire()),
        channels: Field::Is(channels.iter().map(|channel| channel_wire(channel)).collect()),
        threads: if kept.threads.is_present() || !threads.is_empty() {
            Field::Is(threads.iter().map(|channel| channel_wire(channel)).collect())
        } else {
            Field::Absent
        },
        members: Field::Is(everybody.iter().filter(|member| is_kept(member.user.id)).map(|member| member.to_wire()).collect()),
        member_count: counts.map_or(kept.member_count, |counts| Field::Is(counts.member_count)),
        online_count: counts.map_or(kept.online_count, |counts| Field::Is(counts.online_count)),
        // Calls and stages are over or different by the next start.
        voice_states: Field::Absent,
        stage_instances: Field::Absent,
        stage_counts: Field::Absent,
        presences: Field::Absent,
        ..kept.clone()
    }
}

fn read_state_wire(channel_id: Id) -> Option<wire::ReadState> {
    let state = read_states().get_if_exists(channel_id)?;
    let pins = state.acknowledged_pin_timestamp.get();
    let version = state.server_version.borrow().clone();
    Some(wire::ReadState {
        id: channel_id,
        mention_count: Field::Is(read_states().get_mention_count(channel_id)),
        last_message_id: state.ack_message_id().into(),
        last_pin_timestamp: (pins > 0.0).then(|| When::from_ms(pins)).into(),
        version: version.into(),
    })
}

/// `captureDemotionSnapshot`: `None` until the server has told something. `needed`: community and person.
pub(super) fn capture(needed: &FxHashSet<(Id, Id)>) -> Option<Ready> {
    let kept = KEPT.with_borrow(Clone::clone)?;
    let guilds: Vec<_> = kept.guilds.iter().map(|guild| guild_wire(guild, needed)).collect();
    let mut seen = FxHashSet::default();
    let of_guilds = guilds.iter().flat_map(|guild| guild.members.value().into_iter().flatten());
    let of_relationships = kept.relationships.value().into_iter().flatten().map(|relationship| relationship.id);
    let people = of_guilds.filter_map(|member| Some(member.user.value()?.id)).chain(of_relationships);
    let presences: Vec<wire::Presence> = people
        .filter(|id| seen.insert(*id) && Some(*id) != users().current_user_id())
        .filter_map(|id| {
            let status = presence().get_status(id);
            (&*status != "offline").then(|| wire::Presence {
                user: Field::Is(users().get_user(id).map_or(wire::User { id, ..Default::default() }, |user| user.to_wire())),
                status: Field::Is(status),
                ..Default::default()
            })
        })
        .collect();
    let known_users = kept.users.value().into_iter().flatten().map(|user| user.id);
    let users_now = known_users.filter_map(|id| Some(users().get_user(id)?.to_wire())).collect();
    Some(Ready {
        session_id: Default::default(),
        user: users().current_user().map_or_else(|| kept.user.clone(), |user| user.to_wire()),
        guilds,
        private_channels: Field::Is(
            (channels().get_private_channels().iter())
                .filter(|channel| !channel.is_personal_notes())
                .map(|channel| channel_wire(channel))
                .collect(),
        ),
        pinned_dms: Field::Is(user_pinned_dm().pinned_dms().to_vec()),
        users: Field::Is(users_now),
        read_states: Field::Is(read_states().get_channel_ids().into_iter().filter_map(read_state_wire).collect()),
        presences: Field::Is(presences),
        ..(*kept).clone()
    })
}

pub(super) fn start() {
    on_event(|event| rx::untracked(|| follow(event))).forever();
}
