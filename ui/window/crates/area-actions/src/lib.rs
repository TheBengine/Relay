// SPDX-License-Identifier: AGPL-3.0-or-later

//! P6: message actions, reactions, pins, inbox, threads, forum.

mod message;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    message::register();
}
