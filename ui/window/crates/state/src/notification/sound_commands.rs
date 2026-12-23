// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/commands/SoundCommands.ts

use super::sound::{sound, SoundPlayOptions, SoundType};

const BYPASS: SoundPlayOptions = SoundPlayOptions { bypass_self_deafened: true, ignore_group_cooldown: false };

pub fn play_sound(kind: SoundType, looped: bool) {
    sound().play_sound(kind, looped, SoundPlayOptions::default());
}
pub fn play_sound_bypassing_self_deafened(kind: SoundType, looped: bool) {
    sound().play_sound(kind, looped, BYPASS);
}
pub fn play_one_shot_sound_immediately_bypassing_self_deafened(kind: SoundType, ignore_group_cooldown: bool) -> bool {
    sound().play_one_shot_sound_immediately(kind, SoundPlayOptions { ignore_group_cooldown, ..BYPASS })
}
