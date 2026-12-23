// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/ActiveInstanceProductName.ts

use super::runtime_config::runtime_config;
use super::served_document_branding::get_served_document_branding;
use base::Str;

pub fn get_active_instance_product_name() -> Str {
    let name = runtime_config().product_name();
    match name.trim() {
        "" => get_served_document_branding().product_name,
        trimmed => trimmed.to_string().into(),
    }
}
