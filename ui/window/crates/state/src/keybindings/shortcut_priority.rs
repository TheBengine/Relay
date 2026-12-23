// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/ShortcutPriority.ts

use crate::input::keybind_commands::KeybindCommand;

pub fn local_shortcut_action_priority(action: KeybindCommand) -> u32 {
    match action {
        KeybindCommand::VoiceDeclineCall => 100,
        KeybindCommand::MessageFocusTextarea => 50,
        KeybindCommand::ChatMarkChannelRead => 10,
        _ => 0,
    }
}
