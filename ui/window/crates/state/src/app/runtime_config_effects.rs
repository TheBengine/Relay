// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeConfigEffects.ts

use super::runtime_config::runtime_config;
use super::runtime_document_branding::{apply_runtime_document_branding, apply_served_document_branding};

/// Tells the transport where the API is, and gives the page the name and the icon of the server.
pub fn install_runtime_config_effects() {
    let routing = || runtime_config().get_snapshot_or_null().map(|of| (of.api_endpoint.clone(), of.api_code_version));
    rx::autorun(move || match routing() {
        Some((base_url, version)) => host::http::configure(Some(&base_url), version),
        None => host::http::configure(None, 0),
    })
    .forever();
    let app_public = rx::Computed::new(|| runtime_config().get_snapshot_or_null().map(|snapshot| snapshot.app_public.clone()));
    rx::autorun(move || match app_public.get() {
        Some(app_public) => apply_runtime_document_branding(&app_public),
        None => apply_served_document_branding(),
    })
    .forever();
}
