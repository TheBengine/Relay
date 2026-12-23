// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeConfigEffects.ts

use super::instance_snapshot_store::snapshot_of_own_server;
use super::runtime_config::runtime_config;
use super::runtime_document_branding::{apply_runtime_document_branding, apply_served_document_branding};
use host::log::Logger;

static LOGGER: Logger = Logger::new("RuntimeConfigEffects");

/// Follows the description that `host::instance` has, and gives the page the name and the icon of the server.
/// `host` itself tells the transport where the API is.
pub fn install_runtime_config_effects() {
    rx::autorun(|| {
        let Some(document) = host::instance::document() else { return };
        rx::untracked(|| match snapshot_of_own_server(&document).and_then(|snapshot| runtime_config().apply_snapshot(snapshot)) {
            Ok(()) => {}
            Err(reason) => LOGGER.error(format!("The server's description cannot be used: {reason}")),
        });
    })
    .forever();
    let app_public = rx::Computed::new(|| runtime_config().get_snapshot_or_null().map(|snapshot| snapshot.app_public.clone()));
    rx::autorun(move || match app_public.get() {
        Some(app_public) => apply_runtime_document_branding(&app_public),
        None => apply_served_document_branding(),
    })
    .forever();
}
