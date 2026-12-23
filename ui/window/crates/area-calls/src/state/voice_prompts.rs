// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/VoicePrompts.ts

use host::synced::{field, preferences::VoicePromptsState, synced_field};
use rx::Obs;

/// Which questions of a call are not asked again.
#[derive(Default)]
pub struct VoicePrompts(Obs<VoicePromptsState>);
impl VoicePrompts {
    pub fn skip_hide_own_camera_confirm(&self) -> bool {
        self.0.with(|prompts| prompts.skip_hide_own_camera_confirm)
    }
    pub fn set_skip_hide_own_camera_confirm(&self, skip: bool) {
        self.0.update(|prompts| prompts.skip_hide_own_camera_confirm = skip);
    }
}
rx::store!(pub fn voice_prompts() -> VoicePrompts = VoicePrompts::default(););

pub fn start() {
    synced_field(field::VOICE_PROMPTS, voice_prompts(), |store| store.0.get(), |store, message| store.0.set(message.clone())).start();
}
