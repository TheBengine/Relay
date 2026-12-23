// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/utils/ThreadViewUtils.ts `getUnreadThreadIds`

use super::channel_threads::channel_threads;
use crate::{read_states, thread_guilds, thread_memberships};
use base::Id;

pub fn get_unread_thread_ids(guild: Id) -> Vec<Id> {
    if !thread_guilds().is_active(Some(guild)) {
        return Vec::new();
    }
    let is_unread = |thread: &Id| {
        thread_memberships().is_member(*thread) && read_states().has_unread(*thread) || read_states().get_mention_count(*thread) > 0
    };
    channel_threads().get_guild_thread_ids(guild).iter().copied().filter(is_unread).collect()
}
