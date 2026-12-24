// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/ClientReadiness.ts

//! Without the switches of the developer tools and the change between accounts.

use crate::boot_state::boot_state_restore;
use crate::initialization;

pub fn is_client_booting() -> bool {
    !initialization().has_completed_initial_load() && !initialization().is_stale()
}

pub fn is_client_reconnecting() -> bool {
    if is_client_booting() || boot_state_restore().stale_grace_active() {
        return false;
    }
    host::gateway::connection().interrupted.get() || !initialization().is_ready()
}
