// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/bootstrap/{index,AuthBootstrap}.tsx and the effects at the start of app/App.tsx

//! From an empty page to the window.

use super::app::App;
use host::gateway::connection;
use host::log::Logger;
use host::session::session;
use state::slots;
use view::prelude::*;

static LOG: Logger = Logger::new("Boot");
const RETRY_MS: [f64; 5] = [500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0];

/// The server may start after the window does.
async fn find_server_later() {
    for wait in RETRY_MS.into_iter().chain(std::iter::repeat(RETRY_MS[RETRY_MS.len() - 1])) {
        host::timers::sleep(wait).await;
        if host::instance::resolve().await.is_ok() {
            break;
        }
    }
    if session().is_authenticated() {
        connection().start();
    }
}

/// Draws the window into `root` as soon as it is known who is signed in.
pub async fn boot(root: web::Element) {
    host::storage::app().start().await;
    state::start_stores();
    crate::rail_preferences::start();
    crate::router::root_component::start();
    let server = host::instance::resolve().await;
    session().initialize().await;
    state::live::restore_presence_of_account();
    ui_base::theme::migrate_theme_profiles().await;
    ui_base::overlay::dismiss_guard::install();
    router::bootstrap_synthetic_history();
    router::install_scroll_restoration();
    let shown = view::Root::new(&root);
    shown.render(jsx! { <App /> });
    // For as long as the page is open.
    std::mem::forget(shown);
    match server {
        Ok(_) if session().is_authenticated() => drop(connection().start()),
        Ok(_) => (),
        Err(error) => {
            LOG.warn(format!("the server does not answer yet: {error}"));
            view::spawn(find_server_later());
        }
    }
    if slots::START_RELAY.is_filled() {
        slots::START_RELAY.call(());
    }
}
