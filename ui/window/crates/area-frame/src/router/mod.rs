// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which page stands at which address, and who may see it.

mod guild_channel_router;
mod not_found_page;
pub mod pages;
pub mod redirects;
pub mod root_component;
pub mod routes;

use state::slots;

/// What other areas ask for by address.
pub fn register() {
    slots::OPEN_ROLES_PAGE.fill(|guild| router::transition_to(&routes::guild_roles(guild)));
}
