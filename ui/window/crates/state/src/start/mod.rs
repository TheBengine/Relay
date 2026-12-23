// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the source does while its modules load. A store itself is made when it
//! is first asked for and must not touch others then; here it begins to follow them.

mod app;
mod channel;
mod emoji;
mod guild;
mod interface;
mod keys;
mod member;
mod messages;
mod read;
mod sending;
mod synced;
mod user;

use crate::navigation::router_utils;
use base::Str;
use host::gateway::connection;
use host::session::session;
use std::cell::Cell;

/// Every store begins to follow what it depends on, and the events of the server find their way. Once.
pub fn start_stores() {
    thread_local! { static STARTED: Cell<bool> = const { Cell::new(false) }; }
    if STARTED.replace(true) {
        return;
    }
    if cfg!(target_arch = "wasm32") {
        interface::start();
    }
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
    crate::boot_state::start();
    crate::live::start();
    crate::slots::NAVIGATE.fill(|path: Str| router_utils::transition_to(path));
    if cfg!(target_arch = "wasm32") {
        router::on_intercept(router_utils::try_intercept_channel_navigation_path);
    }
}

/// Everything the window knows comes to life. The app calls it once, before it draws anything that reads a store:
///
/// ```ignore
/// view::spawn(async {
///     let started = state::start().await;            // the values of the last time are there now
///     state::navigation().initialize(router);        // what is selected follows the address
///     render(started);                               // `Err`: the server did not answer; call it again to try again
/// });
/// ```
///
/// Afterwards `host::session::session()` says who is signed in (or that nobody is, then nothing is connected), and
/// [`crate::initialization`] whether the first READY has come. Signing in, out and to another account needs no other
/// call. Whoever wants to hear of calls, typing, notifications: [`crate::live::on_news`].
pub async fn start() -> Result<(), Str> {
    host::storage::app().start().await;
    // The description of the server says where everything is; the stores follow it as soon as it comes.
    host::instance::resolve().await?;
    start_stores();
    session().initialize().await;
    crate::live::restore_presence_of_account();
    connection().start();
    Ok(())
}
