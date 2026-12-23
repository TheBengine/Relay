// SPDX-License-Identifier: AGPL-3.0-or-later

//! P16: Relay's own screens, start page, voice settings.

mod auth;
mod layout;
mod relay;

pub use layout::StartPage;
pub use relay::relay_startup::start_relay;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {}
