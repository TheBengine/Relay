// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/ThreadConstants.ts

//! The kinds of threads. Who may do what in one is in `state::threads::thread_action_rules`.

use crate::constants::channel_constants::channel_types::{ANNOUNCEMENT_THREAD, GUILD_ANNOUNCEMENT, PUBLIC_THREAD};

/// The kind of a public thread in a channel of this kind.
pub fn public_thread_type_for(parent_type: u32) -> u32 {
    if parent_type == GUILD_ANNOUNCEMENT { ANNOUNCEMENT_THREAD } else { PUBLIC_THREAD }
}
