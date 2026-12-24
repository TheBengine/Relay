// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/constants/AppConstants.ts

use base::constants::status_constants::status_types;
use base::{tr, Str};

pub fn get_status_type_label(status_type: &str) -> Str {
    match status_type {
        status_types::ONLINE => tr!("Online"),
        status_types::DND => tr!("Do not disturb"),
        status_types::IDLE => tr!("Idle"),
        status_types::INVISIBLE => tr!("Invisible"),
        _ => tr!("Offline"),
    }
}
