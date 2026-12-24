// SPDX-License-Identifier: AGPL-3.0-or-later

//! P6: message actions, reactions, pins, inbox, threads, forum.

mod debug;
mod forum;
mod inbox;
mod message;
mod message_command;
mod message_permissions;
mod pins;
mod text_to_speech;
mod reactions;
mod threads;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    debug::register();
    forum::register();
    inbox::register();
    message::register();
    message_command::register();
    pins::register();
    text_to_speech::register();
    reactions::register();
    threads::register();
}
