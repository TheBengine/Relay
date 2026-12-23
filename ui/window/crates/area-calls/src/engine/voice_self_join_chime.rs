// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/VoiceSelfJoinChime.ts

use base::Str;
use host::timers::now;
use ::state::notification::sound_commands::{play_one_shot_sound_immediately_bypassing_self_deafened};
use ::state::notification::sound_utils::SoundType;
use std::cell::RefCell;

const DUPLICATE_WINDOW_MS: f64 = 2000.0;

thread_local! { static LAST: RefCell<Option<(Str, f64)>> = const { RefCell::new(None) }; }

/// The own arrival is told by the server and by the engine; it sounds once.
pub fn play_self_join_chime_once(connection: Option<&Str>) {
    let Some(connection) = connection else { return };
    let now = now();
    let played = LAST.with_borrow(|last| last.as_ref().is_some_and(|(id, at)| id == connection && now - at < DUPLICATE_WINDOW_MS));
    if played {
        return;
    }
    if play_one_shot_sound_immediately_bypassing_self_deafened(SoundType::UserJoin, true) {
        LAST.set(Some((connection.clone(), now)));
    }
}
