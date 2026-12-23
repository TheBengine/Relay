// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/usePrefersReducedMotion.ts

use crate::accessibility::accessibility;

/// Components follow the setting by reading it; this is here for its name.
pub fn use_prefers_reduced_motion() -> bool {
    accessibility().use_reduced_motion()
}
