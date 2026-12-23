// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/KeybindScopeUtils.ts

use crate::input::keybind_commands::{KeybindCommand, KeybindCommand::*};

pub fn is_keybind_allowed_during_voice_call_fullscreen(action: KeybindCommand) -> bool {
    matches!(
        action,
        SystemOpenThemeStudioPopout
            | SystemToggleCustomCss
            | VoiceToggleMute
            | VoiceToggleDeafen
            | VoicePushToTalk
            | VoicePushToTalkPriority
            | VoicePushToMute
            | VoicePriorityVad
            | VoiceToggleVad
            | VoiceToggleCamera
            | VoiceDisconnect
    )
}

/// What needs the text field, which a call that fills its channel hides.
pub fn is_compact_call_textarea_action(action: KeybindCommand) -> bool {
    matches!(
        action,
        MessageFocusTextarea
            | MessageReplyPrev
            | MessageReplyNext
            | MessageEditPrev
            | MessageEditNext
            | ChatFocusTextarea
            | ChatUpload
            | ChatToggleEmoji
            | ChatToggleGif
            | ChatToggleSticker
            | ChatToggleSavedMedia
            | ChatSendVoiceMessage
    )
}
