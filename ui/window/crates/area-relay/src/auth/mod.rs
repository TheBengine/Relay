// SPDX-License-Identifier: AGPL-3.0-or-later

//! `features/auth` as far as Relay shows it: the card of the start page, and signing the window in.

mod auth_brand_panel;
mod auth_card_container;
mod auth_flow;
pub mod auth_layout_context;
mod login_page;
mod runtime_boundary;

pub use auth_brand_panel::AuthBrandPanel;
pub use auth_card_container::AuthCardContainer;
pub use auth_flow::{sign_in_with_session, RELAY_SESSION};
pub use login_page::LoginPage;
pub use runtime_boundary::RuntimeBoundary;
