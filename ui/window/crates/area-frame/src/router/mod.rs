// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which page stands at which address, and who may see it.

mod guild_channel_router;
pub mod in_app_links;
mod not_found_page;
pub mod pages;
pub mod redirects;
pub mod root_component;
pub mod routes;
mod self_assignable_roles_page;

use state::slots;

/// What other areas ask of the pages. `state` itself listens to the router and sends it places.
pub fn register() {
    in_app_links::register();
    slots::OPEN_ROLES_PAGE.fill(|guild| router::transition_to(&routes::guild_roles(guild)));
}
