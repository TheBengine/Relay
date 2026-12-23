// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/commands/ThreadNavigation.ts and hooks/useThreadPanelState

use super::channel_threads::channel_threads;
use super::thread_guilds::thread_guilds;
use super::thread_panel::thread_panel;
use crate::navigation::navigation::{navigation, NavigationMode};
use crate::navigation::{navigation_commands, router_utils, routes};
use crate::Channel;
use base::Id;
use rx::untracked;
use std::rc::Rc;

pub fn open_thread(thread: &Channel, message_id: Option<Id>) {
    let (Some(guild_id), Some(parent_id)) = (thread.guild_id, thread.parent_id) else { return };
    thread_panel().close_create();
    let path = routes::thread_panel(guild_id, parent_id, thread.id, message_id);
    if untracked(|| navigation().thread_id().is_some() && navigation().channel_id() == Some(parent_id)) {
        router_utils::replace_with(path);
    } else {
        router_utils::transition_to(path);
    }
}

pub fn open_thread_full_view(thread: &Channel, message_id: Option<Id>) {
    if thread.guild_id.is_none() {
        return;
    }
    thread_panel().close_create();
    navigation_commands::select_channel(thread.guild_id, Some(thread.id), message_id, NavigationMode::Push);
}

/// `openThreadFromEvent`: with Shift in the whole window.
pub fn open_thread_from_event(thread: &Channel, shift_key: bool) {
    if shift_key {
        open_thread_full_view(thread, None);
    } else {
        open_thread(thread, None);
    }
}

pub fn close_thread_panel() {
    thread_panel().close_create();
    let place = untracked(|| navigation().thread_id().and_then(|_| navigation().guild_id().zip(navigation().channel_id())));
    if let Some((guild_id, channel_id)) = place {
        router_utils::replace_with(routes::guild_channel(guild_id, Some(channel_id)));
    }
}

pub fn open_create_thread(parent: &Channel, message_id: Option<Id>) {
    let Some(guild_id) = parent.guild_id else { return };
    thread_panel().open_create(parent.id, message_id);
    if untracked(|| navigation().channel_id() != Some(parent.id) || navigation().thread_id().is_some()) {
        router_utils::transition_to(routes::guild_channel(guild_id, Some(parent.id)));
    }
}

/// What stands beside a channel.
#[derive(Clone, PartialEq, Debug)]
pub enum ThreadPanelContent {
    Thread(Rc<Channel>),
    /// A new thread, on this message if there is one.
    Create(Option<Id>),
}

/// `useThreadPanelState`. Followed while drawing.
pub fn thread_panel_content(parent: &Channel) -> Option<ThreadPanelContent> {
    if !thread_guilds().is_active(parent.guild_id) {
        return None;
    }
    let open = navigation().thread_id().and_then(|id| channel_threads().get_thread(id));
    if let Some(thread) = open.filter(|thread| thread.parent_id == Some(parent.id)) {
        return Some(ThreadPanelContent::Thread(thread));
    }
    thread_panel().get_create_target(parent.id).map(|target| ThreadPanelContent::Create(target.message_id))
}
