// SPDX-License-Identifier: AGPL-3.0-or-later

//! Who is in which call, and what one has set for oneself in it. Joining and leaving, camera and screen are in
//! `area-calls`; this is what the rail, the channel list and profiles read too.

pub mod call_initiator;
pub mod call_state;
pub mod local_voice_state;
pub mod voice_participant_sort_utils;
pub mod voice_permission_utils;
pub mod voice_session_restore;
pub mod voice_states;

/// The local voice state is read from the storage; the rest follows `area-calls`.
pub fn start() {
    local_voice_state::start();
    call_initiator::start();
    call_state::start();
    voice_session_restore::start();
}
