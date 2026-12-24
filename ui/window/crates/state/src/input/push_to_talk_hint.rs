// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/utils/PushToTalkHint.ts

use super::global_shortcuts::global_shortcuts;
use super::input_keybind::{input_keybind, platform};
use super::keybind_commands::KeybindCommand;
use super::keybind_utils::format_key_combo;
use base::{tr, Str};

fn get_push_to_talk_hint() -> Option<Str> {
    [KeybindCommand::VoicePushToTalk, KeybindCommand::VoicePushToTalkPriority].into_iter().find_map(|action| {
        let trigger = global_shortcuts().portal_trigger(action);
        trigger.filter(|trigger| !trigger.is_empty()).or_else(|| {
            let combo = input_keybind().get_by_action(action).combo;
            Some(format_key_combo(&combo, platform().apple)).filter(|text| !text.is_empty()).map(Str::from)
        })
    })
}

/// `with_key` writes the label around the key's name.
pub fn get_push_to_talk_hold_label(with_key: impl FnOnce(Str) -> Str) -> Str {
    match get_push_to_talk_hint() {
        Some(hint) => with_key(hint),
        None => tr!("Push-to-talk is on. Hold your push-to-talk key to speak."),
    }
}
