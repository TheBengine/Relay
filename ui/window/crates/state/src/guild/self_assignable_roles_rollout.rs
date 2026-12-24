// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/SelfAssignableRolesRollout.ts

use base::Id;

#[derive(Default)]
pub struct SelfAssignableRolesRolloutStore {}

impl SelfAssignableRolesRolloutStore {
    /// An experiment of Fluxer's own service; without its answer the source says no, also for a community.
    pub fn enabled(&self) -> bool {
        false
    }

    pub fn is_active_in(&self, _guild_id: Option<Id>) -> bool {
        self.enabled()
    }
}

rx::store!(pub fn self_assignable_roles_rollout() -> SelfAssignableRolesRolloutStore = SelfAssignableRolesRolloutStore::default(););
