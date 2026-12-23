// SPDX-License-Identifier: AGPL-3.0-or-later

//! P10: the profile window, menus on people, custom status.

mod dm_action_utils;
mod menus;
mod moderation;
mod relationship;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    relationship::register();
    menus::register();
    moderation::register();
}
