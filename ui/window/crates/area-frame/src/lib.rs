// SPDX-License-Identifier: AGPL-3.0-or-later

//! P1: window frame, rail, user area, routes.

mod alerts;
mod awaiting;
mod boot_state;
mod hooks;
mod input;
mod layout;
mod rail_preferences;
mod router;
mod window;

pub use window::boot;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    state::slots::OPEN_LOGOUT.fill(alerts::logout_modal::open_logout);
    router::register();
}
