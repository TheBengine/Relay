// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/bootstrap/{index,AuthBootstrap}.tsx and the effects at the start of app/App.tsx

//! From an empty page to the window.

use super::app::App;
use host::gateway::{connection, Presence, Surroundings};
use host::log::Logger;
use host::session::session;
use state::slots;
use base::Id;
use view::prelude::*;

static LOG: Logger = Logger::new("Boot");
const RETRY_MS: [f64; 5] = [500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0];

fn own_presence() -> Option<Presence> {
    let status = rx::untracked(|| state::local_presence().get_status());
    Some(Presence { status, ..Default::default() })
}

/// The community that is open, or that of the open channel.
fn selected_guild() -> Option<Id> {
    rx::untracked(|| {
        let of_channel = || state::channels().get_channel(state::selected_channel().current_channel_id()?)?.guild_id;
        state::selected_guild().selected_guild_id().or_else(of_channel)
    })
}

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
    state::start();
    crate::rail_preferences::start();
    crate::router::root_component::start();
    crate::awaiting::live::start();
    let server = host::instance::resolve().await;
    session().initialize().await;
    ui_base::theme::migrate_theme_profiles().await;
    connection().install(Surroundings {
        selected_guild,
        presence: own_presence,
        is_mobile: || false,
        shows_restored_view: || rx::untracked(|| state::initialization().is_stale()),
    });
    ui_base::overlay::dismiss_guard::install();
    router::bootstrap_synthetic_history();
    router::install_scroll_restoration();
    let shown = view::Root::new(&root);
    shown.render(jsx! { <App /> });
    // For as long as the page is open.
    std::mem::forget(shown);
    state::navigation_side_effects().initialize();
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
