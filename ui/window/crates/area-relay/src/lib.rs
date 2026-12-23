// SPDX-License-Identifier: AGPL-3.0-or-later

//! P16: Relay's own screens, start page, voice settings.

mod auth;
mod layout;
mod relay;

use state::slots;
use view::prelude::*;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::START_PAGE.fill(|()| jsx! { <layout::StartPage/> });
    slots::START_RELAY.fill(|()| relay::relay_startup::start_relay());
}
