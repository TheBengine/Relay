// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/events/*.ts

#[allow(unused_imports)] // a store's own method goes first
use crate::channel::awaited::*;
use crate::live::news::{tell, News};
use crate::navigation::{router_utils, routes};
use crate::threads::thread_action_rules::is_thread_moderator_for;
use crate::*;
use base::wire::{self, Field};
use base::Id;
use host::gateway::event;
use std::collections::HashSet;

/// `getOpenThreadIds`
fn get_open_thread_ids() -> HashSet<Id> {
    let shown = navigation().channel_id().filter(|id| channels().get_channel(*id).is_some_and(|channel| channel.is_thread()));
    navigation().thread_id().into_iter().chain(shown).collect()
}

/// Back to the channel beside which the thread stood.
fn close_panel() {
    if let (Some(guild_id), Some(channel_id)) = (navigation().guild_id(), navigation().channel_id()) {
        router_utils::replace_with(routes::guild_channel(guild_id, Some(channel_id)));
    }
}

pub(super) fn handle_thread_create(data: &wire::Channel) {
    if !thread_guilds().is_active(data.guild_id.cloned()) {
        return;
    }
    channel_threads().upsert(data, None, false);
    let parent = data.parent_id.cloned().and_then(|id| channels().get_channel(id));
    if let Some(parent) = parent.filter(|parent| data.newly_created.or(false) && parent.is_thread_only()) {
        if parent.last_message_id.is_none_or(|last| data.id > last) {
            let update = wire::Channel { last_message_id: Field::Is(data.id), ..Default::default() };
            let bumped = parent.with_updates(&update).to_wire();
            channels().handle_channel_create(&bumped);
            read_states().handle_channel_create(&bumped);
            guild_read_state().handle_generic_update(parent.id);
        }
    }
    tell(News::PlacesChanged);
}

pub(super) fn handle_thread_update(data: &wire::Channel) {
    if thread_guilds().is_active(data.guild_id.cloned()) {
        channel_threads().upsert(data, None, false);
        tell(News::PlacesChanged);
    }
}

pub(super) fn handle_thread_delete(data: &event::ThreadDelete) {
    if !thread_guilds().is_active(data.guild_id) {
        return;
    }
    let panel_open = navigation().thread_id() == Some(data.id);
    channel_threads().handle_thread_delete(data);
    messaging_messages().handle_cleanup();
    //LATER let parent = data.parent_id.cloned().and_then(|id| channels().get_channel(id)).filter(|parent| parent.is_thread_only());
    //LATER if let Some(parent) = parent.filter(|parent| parent.last_message_id != Some(data.id)) {
    //LATER     if read_states().last_message_id(parent.id) == Some(data.id) {
    //LATER         read_states().handle_forum_post_discarded(parent.id, parent.last_message_id);
    //LATER         guild_read_state().handle_generic_update(parent.id);
    //LATER     }
    //LATER }
    if panel_open {
        close_panel();
    }
    tell(News::PlacesChanged);
}

pub(super) fn handle_thread_list_sync(data: &event::ThreadListSync) {
    if thread_guilds().is_active(data.guild_id) {
        channel_threads().handle_list_sync(data, &get_open_thread_ids());
        tell(News::PlacesChanged);
    }
}

pub(super) fn handle_thread_member_list_update(data: &event::ThreadMemberList) {
    if thread_guilds().is_active(data.guild_id) {
        thread_roster().handle_list_update(data);
    }
}

pub(super) fn handle_thread_member_update(data: &event::GuildThreadMember) {
    if !thread_guilds().is_active(data.guild_id) || !channel_threads().is_current_user(data.member.user_id.cloned()) {
        return;
    }
    if let Some(thread_id) = data.member.id.cloned() {
        thread_memberships().set(thread_id, &data.member);
        guild_read_state().handle_generic_update(thread_id);
    }
}

pub(super) fn handle_thread_members_update(data: &event::ThreadMembersUpdate) {
    if !thread_guilds().is_active(data.guild_id) {
        return;
    }
    let thread = channels().get_channel(data.id);
    if let Some(thread) = thread.as_ref().filter(|thread| thread.is_thread() && thread.member_count() != data.member_count) {
        let update = wire::Channel { member_count: Field::Is(data.member_count), ..Default::default() };
        channels().upsert_thread(&thread.with_updates(&update).to_wire());
    }
    for member in data.added_members.iter().filter(|member| channel_threads().is_current_user(member.user_id.cloned())) {
        thread_memberships().set(data.id, member);
        guild_read_state().handle_generic_update(data.id);
    }
    if !data.removed_member_ids.iter().any(|id| channel_threads().is_current_user(Some(*id))) {
        return;
    }
    thread_memberships().remove(data.id);
    guild_read_state().handle_generic_update(data.id);
    if thread.is_some_and(|thread| thread.is_private_thread() && !is_thread_moderator_for(&thread)) {
        let panel_open = navigation().thread_id() == Some(data.id);
        channel_threads().delete_thread(data.id);
        if panel_open {
            close_panel();
        }
    }
}

pub(super) fn handle_forum_unreads(data: &event::ForumUnreads) {
    if thread_guilds().is_active(data.guild_id) {
        //LATER forum_read_state().handle_forum_unreads(data);
    }
}
