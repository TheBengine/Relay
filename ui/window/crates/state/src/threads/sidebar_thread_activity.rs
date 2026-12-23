// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/utils/SidebarThreadActivity.ts

use super::channel_threads::channel_threads;
use super::thread_memberships::thread_memberships;
use super::thread_notification_utils::is_thread_muted_in_sidebar;
use crate::{read_states, Channel};
use base::Id;

pub fn is_sidebar_thread_unread(thread: &Channel) -> bool {
    thread_memberships().is_member(thread.id) && !is_thread_muted_in_sidebar(thread) && read_states().has_unread(thread.id)
}

pub fn has_sidebar_thread_activity(thread: &Channel) -> bool {
    read_states().get_mention_count(thread.id) > 0 || is_sidebar_thread_unread(thread)
}

/// Whether something happened in the threads under a channel, and whether somebody was mentioned there.
pub fn get_sidebar_thread_activity(parent_id: Id) -> (bool, bool) {
    let mut has_activity = false;
    for thread in channel_threads().get_sidebar_threads(parent_id, None) {
        if read_states().get_mention_count(thread.id) > 0 {
            return (true, true);
        }
        has_activity |= is_sidebar_thread_unread(&thread);
    }
    (has_activity, false)
}
