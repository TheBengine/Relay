// SPDX-License-Identifier: AGPL-3.0-or-later

//! P10: the profile window, menus on people, custom status.

mod card;
mod dm_action_utils;
mod menus;
mod moderation;
mod popout;
mod profile_window;
mod relationship;
mod report_flow;
mod status;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    card::register();
    profile_window::register();
    relationship::register();
    report_flow::register();
    menus::register();
    moderation::register();
    popout::register();
    status::register();
}
