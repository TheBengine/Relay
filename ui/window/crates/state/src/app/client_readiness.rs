// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/ClientReadiness.ts

//! Without the switches of the developer tools, the change between accounts and the grace of a restored start.

use crate::initialization;

pub fn is_client_booting() -> bool {
    !initialization().has_completed_initial_load() && !initialization().is_stale()
}

pub fn is_client_reconnecting() -> bool {
    if is_client_booting() {
        return false;
    }
    host::gateway::connection().interrupted.get() || !initialization().is_ready()
}
