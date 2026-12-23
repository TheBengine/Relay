// SPDX-License-Identifier: AGPL-3.0-or-later

//! P6: message actions, reactions, pins, inbox, threads, forum.

pub mod pins;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    pins::register();
pub mod inbox;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    inbox::register();
}
