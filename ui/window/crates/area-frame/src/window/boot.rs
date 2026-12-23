// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/bootstrap/{index,AuthBootstrap}.tsx and the effects at the start of app/App.tsx

//! From an empty page to the window.

use super::app::App;
use crate::boot_state;
use host::log::Logger;
use host::session::session;
use state::boot_state::after_boot_reveal;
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
    host::storage::app().start().await;
    super::connect::register();
    state::start_stores();
    super::connect::connect();
    crate::rail_preferences::start();
    crate::router::root_component::start();
    let restored = boot_state::restore().await;
    let started = if restored { Ok(()) } else { state::start().await };
    if let Err(error) = &started {
        LOG.warn(format!("the server does not answer yet: {error}"));
        session().initialize().await;
    }
    ui_base::theme::migrate_theme_profiles().await;
    ui_base::theme::theme_library().init().await;
    ui_base::overlay::dismiss_guard::install();
    router::bootstrap_synthetic_history();
    router::install_scroll_restoration();
    // The grey window that a script in the page drew.
    root.set_inner_html("");
    let shown = view::Root::new(&root);
    shown.render(jsx! { <App /> });
    // For as long as the page is open.
    std::mem::forget(shown);
    view::spawn(boot_state::reveal(restored));
    if started.is_err() {
        view::spawn(find_server_later());
    } else if restored {
        // The stores hold the last visit; now the server says what is new.
        view::spawn(async {
            if state::start().await.is_err() {
                find_server_later().await;
            }
        });
    }
    after_boot_reveal(Box::new(|| {
        boot_state::install_shell_hint();
        boot_state::install_writer();
        if slots::START_RELAY.is_filled() {
            slots::START_RELAY.call(());
        }
    }));
}
