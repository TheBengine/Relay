// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/bootstrap/{index,AuthBootstrap}.tsx and the effects at the start of app/App.tsx

//! From an empty page to the window.

use super::app::App;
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
        if state::start().await.is_ok() {
            break;
        }
    }
}

/// Draws the window into `root` as soon as it is known who is signed in.
pub async fn boot(root: web::Element) {
    ui_base::theme::capture_custom_css_off_from_location();
    host::storage::app().start().await;
    super::connect::register();
    state::start_stores();
    super::connect::connect();
    crate::rail_preferences::start();
    crate::router::root_component::start();
    let started = state::start().await;
    if let Err(error) = &started {
        LOG.warn(format!("the server does not answer yet: {error}"));
        session().initialize().await;
    }
    ui_base::theme::migrate_theme_profiles().await;
    ui_base::theme::theme_library().init().await;
    ui_base::overlay::dismiss_guard::install();
    router::bootstrap_synthetic_history();
    router::install_scroll_restoration();
    let shown = view::Root::new(&root);
    shown.render(jsx! { <App /> });
    // For as long as the page is open.
    std::mem::forget(shown);
    if started.is_err() {
        view::spawn(find_server_later());
    }
    if slots::START_RELAY.is_filled() {
        slots::START_RELAY.call(());
    }
}
