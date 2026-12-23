// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessageCommands.tsx

//! What changes only here, without asking the server.

use super::LOGGER;
use crate::messaging::awaited::*;
use crate::messaging::tasks::spawn;
use crate::messaging::textarea_focus::{focus_textarea, FocusTextarea};
use crate::{message_edit, message_reply, messaging_messages};
use base::{wire, Id};
use host::timers::sleep;
use ui::accessibility::accessibility;

/// Once more after the menu or dialog that was used has closed and given the focus back.
const FOCUS_AGAIN_MS: f64 = 300.0;

pub fn delete_local(channel_id: Id, message_id: Id) {
    LOGGER.debug(format!("Deleting message {message_id} locally in channel {channel_id}"));
    messaging_messages().handle_message_delete(message_id, channel_id);
    message_reply().handle_message_delete(channel_id, message_id);
}

pub fn reveal_message(channel_id: Id, message_id: Option<Id>) {
    LOGGER.debug(format!("Revealing message {message_id:?} in channel {channel_id}"));
    messaging_messages().handle_message_reveal(channel_id, message_id);
}

pub fn start_reply(channel_id: Id, message_id: Id, mentioning: bool) {
    LOGGER.debug(format!("Starting reply to message {message_id} in channel {channel_id}, mentioning={mentioning}"));
    message_reply().start_reply(channel_id, message_id, mentioning);
    let focus = move || focus_textarea(FocusTextarea { channel_id: Some(channel_id), enter_keyboard_mode: false });
    focus();
    #[cfg(target_arch = "wasm32")]
    std::mem::forget(view::Frame::next(move |_| focus()));
    spawn(async move {
        sleep(FOCUS_AGAIN_MS).await;
        focus();
    });
}

pub fn stop_reply(channel_id: Id) {
    LOGGER.debug(format!("Stopping reply in channel {channel_id}"));
    message_reply().stop_reply(channel_id);
}

pub fn set_reply_mentioning(channel_id: Id, mentioning: bool) {
    LOGGER.debug(format!("Setting reply mentioning in channel {channel_id}: {mentioning}"));
    message_reply().set_mentioning(channel_id, mentioning);
}

pub fn start_edit(channel_id: Id, message_id: Id, initial_content: &str) {
    LOGGER.debug(format!("Starting edit for message {message_id} in channel {channel_id}"));
    let preserve = accessibility().preserve_edit_draft.get_untracked();
    let draft_content = preserve.then(|| rx::untracked(|| message_edit().get_draft_content(message_id))).flatten();
    message_edit().start_editing(channel_id, message_id, draft_content.as_deref().unwrap_or(initial_content));
}

pub fn stop_edit(channel_id: Id) {
    LOGGER.debug(format!("Stopping edit in channel {channel_id}"));
    message_edit().stop_editing(channel_id);
}

pub fn create_optimistic(channel_id: Id, message: &wire::Message) {
    LOGGER.debug(format!("Creating optimistic message in channel {channel_id}"));
    messaging_messages().handle_incoming_message(channel_id, message);
}

pub fn create_local(channel_id: Id, message: &wire::Message) -> bool {
    LOGGER.debug(format!("Creating local message in channel {channel_id}"));
    messaging_messages().handle_local_message(channel_id, message)
}

pub fn delete_optimistic(channel_id: Id, message_id: Id) {
    LOGGER.debug(format!("Deleting optimistic message {message_id} in channel {channel_id}"));
    messaging_messages().handle_message_delete(message_id, channel_id);
}

pub fn send_error(channel_id: Id, nonce: Id) {
    LOGGER.debug(format!("Message send error for nonce {nonce} in channel {channel_id}"));
    messaging_messages().handle_send_failed(channel_id, nonce);
}

pub fn retry_local(channel_id: Id, message_id: Id) {
    LOGGER.debug(format!("Retrying optimistic message {message_id} in channel {channel_id}"));
    messaging_messages().handle_send_retry(channel_id, message_id);
}
