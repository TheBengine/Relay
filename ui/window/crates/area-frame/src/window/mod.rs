// SPDX-License-Identifier: AGPL-3.0-or-later

mod app;
pub mod app_notification_badge;
mod boot;
pub mod connect;
pub mod document_title;
pub mod use_window_event_listeners;
#[allow(clippy::module_inception)]
pub mod window;

pub use boot::boot;
pub use document_title::{push_document_title_parts, set_document_title_badge, use_document_title};
pub use use_window_event_listeners::use_window_event_listeners;
pub use window::window;
