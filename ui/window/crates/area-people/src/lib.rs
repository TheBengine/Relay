// SPDX-License-Identifier: AGPL-3.0-or-later

//! P3: friends, direct messages, member lists.

/// The list of direct messages, the friends page, a direct conversation.
pub mod direct_message;
/// Groups: their avatar, menus and windows, and the menu of a direct conversation.
pub mod group;
/// Members beside a channel and on the Members page.
pub mod members;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    direct_message::register();
    group::register();
    members::register();
    state::slots::CONFIRM.fill(shared::confirm_modal::open);
}
