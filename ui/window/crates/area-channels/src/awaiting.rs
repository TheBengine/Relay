// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for stores that are not there yet: the same question, an empty answer.
//! Slots nobody may have filled are asked here too, so that they do not warn on every drawing.

use base::Id;
use state::slots::{self, SidebarThreads, VoiceChannel, VoiceConnection};
use state::{Channel, User};
use std::rc::Rc;
use view::Node;

// features/read_state/state/ReadStates.ts, features/forum/utils/ForumReadState.ts `hasForumUnread`
pub fn has_unread(_channel: &Channel) -> bool {
    false
}
pub fn mention_count(_channel: Id) -> u32 {
    0
}
pub fn read_states_version() -> u32 {
    0
}

pub fn voice_connection() -> VoiceConnection {
    if slots::VOICE_CONNECTION.is_filled() { slots::VOICE_CONNECTION.call(()) } else { VoiceConnection::default() }
}
pub fn voice_user_count(at: VoiceChannel) -> u32 {
    if slots::VOICE_USER_COUNT.is_filled() { slots::VOICE_USER_COUNT.call(at) } else { 0 }
}
pub fn call_encrypted(channel: Id) -> bool {
    slots::CALL_ENCRYPTED.is_filled() && slots::CALL_ENCRYPTED.call(channel)
}
pub fn call_fullscreen() -> bool {
    slots::CALL_FULLSCREEN.is_filled() && slots::CALL_FULLSCREEN.call(())
}
pub fn voice_participants(at: VoiceChannel) -> Node {
    if slots::VOICE_PARTICIPANTS.is_filled() { slots::VOICE_PARTICIPANTS.call(at) } else { Node::Empty }
}
pub fn collapsed_voice_participants(guild: Id, channels: Vec<Id>) -> Node {
    if slots::COLLAPSED_VOICE_PARTICIPANTS.is_filled() {
        slots::COLLAPSED_VOICE_PARTICIPANTS.call((guild, channels))
    } else {
        Node::Empty
    }
}
pub fn collapsed_voice_avatars(at: VoiceChannel) -> Node {
    if slots::COLLAPSED_VOICE_AVATARS.is_filled() { slots::COLLAPSED_VOICE_AVATARS.call(at) } else { Node::Empty }
}
pub fn typing_users(channel: Id) -> Vec<Rc<User>> {
    if slots::TYPING_USERS.is_filled() { slots::TYPING_USERS.call(channel) } else { Vec::new() }
}
pub fn sidebar_threads(asked: SidebarThreads) -> Node {
    if slots::SIDEBAR_THREADS.is_filled() { slots::SIDEBAR_THREADS.call(asked) } else { Node::Empty }
}
/// Is there activity, and does it mention me?
pub fn sidebar_thread_activity(channel: Id) -> (bool, bool) {
    if slots::SIDEBAR_THREAD_ACTIVITY.is_filled() { slots::SIDEBAR_THREAD_ACTIVITY.call(channel) } else { (false, false) }
}
pub fn relay_kind_mark(guild: Id, size: u32) -> Node {
    if slots::RELAY_KIND_MARK.is_filled() { slots::RELAY_KIND_MARK.call((guild, size)) } else { Node::Empty }
}
