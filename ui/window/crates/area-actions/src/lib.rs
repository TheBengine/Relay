// SPDX-License-Identifier: AGPL-3.0-or-later

//! P6: message actions, reactions, pins, inbox, threads, forum.

pub mod forum;
pub mod inbox;
pub mod message_command;
pub mod message_permissions;
pub mod pins;
pub mod threads;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    forum::register();
    inbox::register();
    message_command::register();
    pins::register();
    threads::register();
}
