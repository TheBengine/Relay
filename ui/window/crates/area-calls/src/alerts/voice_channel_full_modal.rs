// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/alerts/VoiceChannelFullModal.tsx

use base::{tr, Str};
use ui::dialogs::alerts::show_generic_error_modal;

pub fn show_voice_channel_full_modal() {
    show_generic_error_modal(
        Some(tr!("Voice channel full").into()),
        Str::from(tr!("This voice channel is at its user limit. Try again later or join a different channel.")),
    );
}
