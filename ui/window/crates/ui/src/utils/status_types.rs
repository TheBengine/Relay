// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/StatusConstants.ts and fluxer_app/src/features/app/constants/AppConstants.ts

use base::constants::status_constants::status_types::{DND, ENTRIES, IDLE, INVISIBLE, OFFLINE, ONLINE};
use view::Str;

/// A status nobody knows counts as offline.
pub fn normalize_status(status: &str) -> &'static str {
    ENTRIES.iter().find(|(_, known)| *known == status).map_or(OFFLINE, |(_, known)| known)
}

pub fn is_offline_status(status: &str) -> bool {
    status == OFFLINE || status == INVISIBLE
}

/// `getStatusTypeLabel`
pub fn status_type_label(status: &str) -> Str {
    match normalize_status(status) {
        ONLINE => base::tr!(base::texts::ONLINE),
        DND => base::tr!("Do not disturb"),
        IDLE => base::tr!(base::texts::IDLE),
        INVISIBLE => base::tr!("Invisible"),
        _ => base::tr!(base::texts::OFFLINE),
    }
}
