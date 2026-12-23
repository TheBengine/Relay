// SPDX-License-Identifier: AGPL-3.0-or-later

//! P1: window frame, rail, user area, routes.

pub mod alerts;
pub mod awaiting;
pub mod boot_state;
pub mod hooks;
pub mod input;
pub mod layout;
pub mod rail_preferences;
pub mod router;
pub mod window;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    state::slots::OPEN_LOGOUT.fill(alerts::logout_modal::open_logout);
    router::register();
}
