// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/keybind_manager/handlers/messageHandlers.ts

use super::awaited::AwaitedMessageFocus;
use super::keybind_manager::KeybindManager;
use crate::input::keybind_commands::KeybindCommand;
use crate::slots::{AdjacentMessage, AskedOfMessage, MessageCommand, ADJACENT_MESSAGE, MESSAGE_COMMAND};
use crate::{active_composer, message_focus};

const OF_MESSAGE: [(KeybindCommand, MessageCommand); 13] = [
    (KeybindCommand::MessageEdit, MessageCommand::Edit),
    (KeybindCommand::MessageDelete, MessageCommand::Delete),
    (KeybindCommand::MessagePin, MessageCommand::Pin),
    (KeybindCommand::MessageReact, MessageCommand::React),
    (KeybindCommand::MessageReply, MessageCommand::Reply),
    (KeybindCommand::MessageForward, MessageCommand::Forward),
    (KeybindCommand::MessageCopyText, MessageCommand::CopyText),
    (KeybindCommand::MessageSpeak, MessageCommand::Speak),
    (KeybindCommand::MessageMarkUnread, MessageCommand::MarkUnread),
    (KeybindCommand::MessageBookmark, MessageCommand::ToggleBookmark),
    (KeybindCommand::MessageToggleEmbeds, MessageCommand::ToggleSuppressEmbeds),
    (KeybindCommand::MessageCopyLink, MessageCommand::CopyLink),
    (KeybindCommand::MessageCopyId, MessageCommand::CopyId),
];
/// (shortcut, edit, next)
const ADJACENT: [(KeybindCommand, bool, bool); 4] = [
    (KeybindCommand::MessageReplyPrev, false, false),
    (KeybindCommand::MessageReplyNext, false, true),
    (KeybindCommand::MessageEditPrev, true, false),
    (KeybindCommand::MessageEditNext, true, true),
];

pub fn register_message_handlers(host: &'static KeybindManager) {
    for (action, command) in OF_MESSAGE {
        host.register(action, move |asked| {
            let message = asked.focused_message.clone().filter(|_| asked.press);
            let message = message.or_else(|| asked.press.then(|| message_focus().get_focused_message()).flatten());
            if let Some(message) = message {
                MESSAGE_COMMAND.call(AskedOfMessage { command, message, channel: asked.focused_channel.clone() });
            }
        });
    }
    for (action, edit, next) in ADJACENT {
        host.register(action, move |asked| {
            if let Some(channel) = host.current_channel_id().filter(|_| asked.press) {
                ADJACENT_MESSAGE.call(AdjacentMessage { channel: active_composer().resolve(channel), edit, next });
            }
        });
    }
}
