// SPDX-License-Identifier: AGPL-3.0-or-later

//! P1: window frame, rail, user area, routes.

pub mod alerts;
pub mod awaiting;
pub mod hooks;
pub mod layout;
pub mod rail_preferences;
pub mod router;
pub mod window;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    state::slots::OPEN_LOGOUT.fill(alerts::logout_modal::open_logout);
    router::register();
    state::slots::USE_DOCUMENT_TITLE.fill(window::use_document_title);
    state::slots::CLOSE_MENUS.fill(|()| ui_base::state::popouts().close_all());
    state::slots::WINDOW_IS_FOCUSED.fill(|()| window::window::window().is_focused());
}
