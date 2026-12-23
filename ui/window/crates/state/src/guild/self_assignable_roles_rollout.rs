// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/SelfAssignableRolesRollout.ts

#[derive(Default)]
pub struct SelfAssignableRolesRolloutStore {}

rx::store!(pub fn self_assignable_roles_rollout() -> SelfAssignableRolesRolloutStore = SelfAssignableRolesRolloutStore::default(););
