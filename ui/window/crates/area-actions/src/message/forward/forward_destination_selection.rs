// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/ForwardDestinationSelection.ts

use super::forward_default_destinations::ForwardDestination;

pub const MAX_FORWARD_DESTINATIONS: usize = 5;

/// The last chosen comes first. `None`: there are as many as there may be.
pub fn toggle_forward_destination(selected: &[ForwardDestination], destination: ForwardDestination) -> Option<Vec<ForwardDestination>> {
    let mut next: Vec<_> = selected.iter().copied().filter(|entry| *entry != destination).collect();
    if next.len() == selected.len() {
        if selected.len() >= MAX_FORWARD_DESTINATIONS {
            return None;
        }
        next.insert(0, destination);
    }
    Some(next)
}
