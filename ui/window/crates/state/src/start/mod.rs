// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the source does while its modules load. A store itself is made when it
//! is first asked for and must not touch others then; here it begins to follow them.

mod app;
mod channel;
mod emoji;
mod guild;
mod keys;
mod member;
mod messages;
mod read;
mod sending;
mod synced;
mod user;

/// Once, before the first component.
pub fn start() {
    app::start();
    synced::start();
    user::start();
    guild::start();
    channel::start();
    member::start();
    emoji::start();
    messages::start();
    sending::start();
    read::start();
    keys::start();
    crate::live::start();
}
