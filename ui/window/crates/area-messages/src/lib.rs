// SPDX-License-Identifier: AGPL-3.0-or-later

//! P4: message list and channel view.

pub mod list;
pub mod page;
mod thread_questions;
pub mod row;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    row::register();
    list::register();
    page::register();
}
