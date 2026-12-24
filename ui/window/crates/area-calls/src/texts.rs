// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/utils/VoiceMessageDescriptors.ts

use base::{tr, Str};

pub fn voice_no_speak_permission_label(is_current_user: bool) -> Str {
    if is_current_user { tr!("You can't speak in this channel") } else { tr!("This participant can't speak in this channel") }
}
pub fn voice_deafened_by_moderators_status_label(is_current_user: bool) -> Str {
    if is_current_user { tr!("You were deafened by moderators") } else { tr!("This participant was deafened by moderators") }
}
pub fn voice_deafened_status_label(is_current_user: bool) -> Str {
    if is_current_user { tr!("You are deafened") } else { tr!("This participant is deafened") }
}
