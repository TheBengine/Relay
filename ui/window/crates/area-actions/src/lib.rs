// SPDX-License-Identifier: AGPL-3.0-or-later

//! P6: message actions, reactions, pins, inbox, threads, forum.

pub mod debug;
pub mod forum;
pub mod inbox;
mod message;
pub mod message_command;
pub mod message_permissions;
pub mod pins;
pub mod reactions;
pub mod text_to_speech;
pub mod threads;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    debug::register();
    forum::register();
    inbox::register();
    message::register();
    message_command::register();
    pins::register();
    reactions::register();
    text_to_speech::register();
    threads::register();
}
