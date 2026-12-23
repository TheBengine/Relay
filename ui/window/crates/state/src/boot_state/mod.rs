// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/{BootStateHydration,BootStateCodec}.ts and the capturing part of BootStateWriter.ts

//! The last visit, kept so that the next start shows it before the server has answered.
//!
//! Left out: putting it back in slices, older messages put off, and the kept colours of code and readings of texts.
//! Here all of it is put back at once; `docs/STATUS.md` says how long that takes.

mod restore;
mod reveal;
mod shell;
#[cfg(test)]
mod tests;
mod viewport;

pub use restore::boot_state_restore;
pub use reveal::{after_boot_reveal, frame_composer, is_boot_reveal_held, register_frame_composer, release_boot_reveal, FrameComposer};
pub use viewport::{channel_viewport, take_restored_scroll, ChannelViewport, RestoredScroll};

use crate::member::member_sidebar::{BootStateMemberList, MemberListRow};
use crate::messaging::channel_messages::{ChannelMessages, LoadCompleteOptions};
use crate::messaging::message_member_load_utils::collect_message_model_guild_member_user_ids;
use crate::messaging::message_references::MessageReferenceState;
use crate::read_state::read_states_shared::{BootStateUnreadBoundary, BootStateUnreadView};
#[allow(unused_imports)] // a store's own method goes first
use crate::*;
use base::constants::channel_constants::message_states;
use base::wire::{self, Field, ProfileWire};
use base::{Id, Str};
use host::account_work;
use host::gateway::event::{MemberListGroup, MemberListItem, Ready};
use host::session::session;
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::rc::Rc;
use ui_base::state::dimension::{dimension, ChannelDimensions};

pub const MAX_MESSAGE_CHANNELS: usize = 25;
pub const MAX_MESSAGES_PER_CHANNEL: usize = 100;
pub const MAX_MEMBER_LISTS: usize = 4;
pub const MAX_MEMBER_LIST_ROWS: usize = 300;
const MAX_PROFILE_BYTES: usize = 128 * 1024;

/// The picture of the screen that belongs to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameRecord {
    pub id: String,
    pub signature: String,
    pub layout: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct MessageWindow {
    channel_id: Id,
    has_more_before: bool,
    has_more_after: bool,
    /// The newest first, as the server gives them.
    messages: Vec<wire::Message>,
}

#[derive(Serialize, Deserialize)]
struct MemberListOfChannel {
    guild_id: Id,
    channel_id: Id,
    list_id: Str,
    groups: Vec<MemberListGroup>,
    rows: Vec<(u32, MemberListItem)>,
    member_count: u32,
    online_count: u32,
}

#[derive(Serialize, Deserialize)]
struct ViewportOfChannel {
    unread: Option<BootStateUnreadView>,
    at_bottom: bool,
    unread_boundary: Option<BootStateUnreadBoundary>,
    anchor: Option<(Id, f64)>,
    /// `scrollTop`, `scrollHeight`, `offsetHeight`.
    dimensions: Option<(f64, f64, f64)>,
}

#[derive(Serialize, Deserialize)]
pub struct BootState {
    pub account_key: Str,
    pub user_id: Id,
    pub frame: Option<FrameRecord>,
    /// What the server said of itself, so that nobody waits for it.
    instance: serde_json::Value,
    ready: Ready,
    messages: Vec<MessageWindow>,
    members: Vec<MemberListOfChannel>,
    channels: BTreeMap<Id, ViewportOfChannel>,
    guild_list_scroll_top: f64,
    profiles: Vec<(Option<Id>, ProfileWire)>,
    /// The pictures that were on the screen.
    pub images: Vec<String>,
}

fn unread_view(channel_id: Id) -> Option<BootStateUnreadView> {
    let state = read_states().get_if_exists(channel_id)?;
    let unread_count = read_states().get_unread_count(channel_id);
    if unread_count == 0 {
        return None;
    }
    Some(BootStateUnreadView {
        ack_message_id: state.ack_message_id(),
        last_message_id: state.last_message_id()?,
        unread_count,
        estimated: state.estimated.get(),
        oldest_unread_message_id: state.oldest_unread_message_id(),
    })
}

/// With the message it answers, which may have come another way.
fn message_wire(message: &Message) -> wire::Message {
    let mut wire = message.to_wire();
    let reference = message.message_reference.as_ref().filter(|_| !wire.referenced_message.is_present());
    if let Some((reference, id)) = reference.and_then(|reference| Some((reference, reference.message_id.cloned()?))) {
        let channel_id = reference.channel_id;
        wire.referenced_message = match message_references().get_message_reference(channel_id, id) {
            MessageReferenceState::Loaded(message) => Field::Is(Box::new(message.to_wire())),
            MessageReferenceState::Deleted => Field::Null,
            MessageReferenceState::NotLoaded => Field::Absent,
        };
    }
    wire
}

fn capture_window(channel_id: Id) -> Option<(MessageWindow, ViewportOfChannel, Vec<Rc<Message>>)> {
    let messages = messaging_messages().get_cached_messages(channel_id)?;
    if !messages.ready || messages.error {
        return None;
    }
    let sent: Vec<Rc<Message>> = messages.messages().iter().filter(|message| message.state == message_states::SENT).cloned().collect();
    if sent.is_empty() {
        return None;
    }
    let measured = channel_viewport(channel_id);
    let at_bottom = measured.as_ref().map_or_else(|| dimension().channel_pinned_to_end(channel_id), |viewport| viewport.at_bottom);
    let anchor = measured.and_then(|viewport| viewport.anchor).filter(|_| !at_bottom);
    let centre = anchor.and_then(|(id, _)| sent.iter().position(|message| message.id == id)).unwrap_or(sent.len() - 1);
    let end = sent.len().min((centre + MAX_MESSAGES_PER_CHANNEL / 2).max(MAX_MESSAGES_PER_CHANNEL));
    let start = end.saturating_sub(MAX_MESSAGES_PER_CHANNEL);
    let kept = sent[start..end].to_vec();
    let dimensions = dimension().channel(channel_id).filter(|_| !at_bottom && start == 0);
    let window = MessageWindow {
        channel_id,
        has_more_before: messages.has_more_before || start > 0,
        has_more_after: messages.has_more_after || end < sent.len(),
        messages: kept.iter().rev().map(|message| message_wire(message)).collect(),
    };
    let viewport = ViewportOfChannel {
        unread: unread_view(channel_id),
        at_bottom,
        unread_boundary: read_states().capture_unread_boundary(channel_id),
        anchor,
        dimensions: dimensions.map(|at| (at.scroll_top, at.scroll_height, at.offset_height)),
    };
    Some((window, viewport, kept))
}

/// The one that is open, then the ones visited before it.
fn tracked_channel_ids() -> Vec<Id> {
    let mut ids: Vec<Id> = selected_channel().current_channel_id().into_iter().collect();
    for visit in selected_channel().sorted_recent_visits() {
        if !ids.contains(&visit.channel_id) {
            ids.push(visit.channel_id);
        }
    }
    ids
}

/// Of the person whose profile stands beside a direct message.
fn capture_profiles() -> Vec<(Option<Id>, ProfileWire)> {
    let channel = selected_channel().current_channel_id().and_then(|id| channels().get_channel(id));
    let recipient = channel.filter(|channel| channel.is_dm()).and_then(|channel| channel.recipient_ids.first().copied());
    let profile = recipient.and_then(|id| user_profile().get_profile(id, None)).map(|profile| profile.to_wire());
    let small = |profile: &ProfileWire| serde_json::to_string(profile).is_ok_and(|text| text.len() <= MAX_PROFILE_BYTES);
    profile.filter(small).map(|profile| (None, profile)).into_iter().collect()
}

fn write_list(list: BootStateMemberList) -> MemberListOfChannel {
    let BootStateMemberList { guild_id, channel_id, list_id, groups, rows, member_count, online_count } = list;
    let rows = rows.iter().map(|(at, row)| (*at, row.write())).collect();
    MemberListOfChannel { guild_id, channel_id, list_id, groups, rows, member_count, online_count }
}

fn read_list(list: &MemberListOfChannel) -> BootStateMemberList {
    BootStateMemberList {
        guild_id: list.guild_id,
        channel_id: list.channel_id,
        list_id: list.list_id.clone(),
        groups: list.groups.clone(),
        rows: list.rows.iter().filter_map(|(at, row)| Some((*at, MemberListRow::read(row)?))).collect(),
        member_count: list.member_count,
        online_count: list.online_count,
    }
}

/// `captureBootState`: `None` while there is nothing worth keeping.
pub fn capture(account_key: &Str, frame: Option<FrameRecord>, images: Vec<String>) -> Option<BootState> {
    rx::untracked(|| {
        let user_id = session().account(account_key)?.user_id;
        let instance = (*host::instance::document()?).clone();
        let mut windows = Vec::new();
        let mut viewports = BTreeMap::new();
        let mut needed = FxHashSet::default();
        for channel_id in tracked_channel_ids() {
            if windows.len() == MAX_MESSAGE_CHANNELS {
                break;
            }
            let Some((window, viewport, kept)) = capture_window(channel_id) else { continue };
            if let Some(guild_id) = channels().get_channel(channel_id).and_then(|channel| channel.guild_id) {
                let people = collect_message_model_guild_member_user_ids(kept.iter().map(|message| &**message), None);
                needed.extend(people.into_iter().map(|id| (guild_id, id)));
            }
            windows.push(window);
            viewports.insert(channel_id, viewport);
        }
        let lists = member_sidebar().capture_recent_lists(MAX_MEMBER_LIST_ROWS);
        Some(BootState {
            account_key: account_key.clone(),
            user_id,
            frame,
            instance,
            ready: shell::capture(&needed)?,
            messages: windows,
            members: lists.into_iter().take(MAX_MEMBER_LISTS).map(write_list).collect(),
            channels: viewports,
            guild_list_scroll_top: dimension().guild_list_scroll_top(),
            profiles: capture_profiles(),
            images,
        })
    })
}

impl BootState {
    pub fn instance(&self) -> Rc<serde_json::Value> {
        Rc::new(self.instance.clone())
    }
}

/// `applyParsedSnapshot`
fn fill_stores(account_key: &str, data: &Rc<Ready>) {
    fn list<T>(field: &Field<Vec<T>>) -> &[T] {
        field.value().map_or(&[], |all| all)
    }
    let all = crate::live::all_channels(data);
    let all: Vec<&wire::Channel> = all.iter().collect();
    let guilds_kept = &data.guilds[..];
    user_note().load_notes(&data.notes.cloned().unwrap_or_default());
    user_pinned_dm().set_pinned_dms(list(&data.pinned_dms));
    favorite_memes().load_favorite_memes(list(&data.favorite_memes));
    web_authn_credentials().set_credentials(list(&data.webauthn_credentials));
    users().hydrate_from_snapshot(account_key, &data.user, list(&data.users));
    relationships().hydrate_from_snapshot(list(&data.relationships));
    guild_availability().load_unavailable_guilds(guilds_kept);
    guilds().hydrate_from_snapshot(guilds_kept);
    if let Some(settings) = data.user_settings.value() {
        user_settings().handle_gateway_ready(settings);
    }
    guild_list().handle_gateway_ready(guilds_kept);
    guild_count().handle_gateway_ready(guilds_kept);
    guild_members().handle_gateway_ready(guilds_kept, false);
    thread_guilds().handle_gateway_ready(guilds_kept);
    channels().hydrate_from_snapshot(&all, data.user.id);
    channel_threads().handle_gateway_ready(guilds_kept);
    guild_verification().handle_gateway_ready();
    permission().handle_gateway_ready();
    member_search().handle_gateway_ready();
    user_guild_settings().hydrate_from_snapshot(list(&data.user_guild_settings));
    read_states().handle_gateway_ready(list(&data.read_states), &all);
    emoji().handle_gateway_ready(guilds_kept);
    emoji_sticker().handle_gateway_ready(guilds_kept);
    presence().handle_gateway_ready(&data.user, guilds_kept, data.presences.value().map(|all| &all[..]));
    guild_read_state().handle_gateway_ready();
}

fn show_window(window: &MessageWindow) {
    let page = LoadCompleteOptions {
        window_messages: &window.messages,
        has_more_before: window.has_more_before,
        has_more_after: window.has_more_after,
        cached: true,
        ..Default::default()
    };
    messaging_messages().seed_from_boot_state(window.channel_id, &page);
    message_references().handle_messages_fetch_success(&window.messages);
}

/// `hydrateBootState`: fills the stores as they were. False when it belongs to somebody else.
pub fn hydrate(kept: BootState) -> bool {
    let me = (session().account_key(), session().user_id());
    if account_work::is_suspended() || me != (Some(kept.account_key.clone()), Some(kept.user_id)) || kept.ready.user.id != kept.user_id {
        return false;
    }
    let ready = Rc::new(kept.ready);
    rx::batch(|| {
        rx::untracked(|| {
            fill_stores(&kept.account_key, &ready);
            shell::adopt(ready.clone());
            kept.messages.iter().for_each(show_window);
            let shown: Vec<Id> = kept.messages.iter().map(|window| window.channel_id).collect();
            read_states().handle_restored_messages(&shown);
            let mut views = Vec::new();
            for (channel_id, viewport) in &kept.channels {
                views.extend(viewport.unread.map(|view| (*channel_id, view)));
            }
            read_states().restore_unread_views(&views);
            for (channel_id, viewport) in &kept.channels {
                read_states().restore_unread_boundary(*channel_id, viewport.unread_boundary);
                viewport::remember(*channel_id, viewport.at_bottom, viewport.anchor);
                let at = if viewport.at_bottom { Some((1.0, 1.0, 0.0)) } else { viewport.dimensions };
                if let Some((scroll_top, scroll_height, offset_height)) = at {
                    dimension().record_channel(*channel_id, ChannelDimensions { scroll_top, scroll_height, offset_height });
                }
            }
            dimension().update_guild_list(kept.guild_list_scroll_top);
            let lists: Vec<BootStateMemberList> = kept.members.iter().map(read_list).collect();
            member_sidebar().seed_from_boot_state(&lists);
            for (guild_id, profile) in &kept.profiles {
                user_profile().handle_profile_create(Rc::new(crate::user::profile::Profile::new(profile, *guild_id)));
            }
        });
        boot_state_restore().enter_stale()
    })
}

/// Follows what the server tells. Once, before anything is told.
pub fn start() {
    shell::start();
    crate::app::resettable_states::register("BootState", shell::forget);
    restore::start();
}

/// Whether a channel shows messages of the last visit that the server has not confirmed.
pub fn shows_restored_window(channel_id: Id) -> bool {
    ChannelMessages::get_cached(channel_id).is_some_and(|messages| messages.cached) && messaging_messages().is_seeded(channel_id)
}
