// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/SelfAssignableRoleEditor.ts

#[derive(Default)]
pub struct SelfAssignableRoleEditorStore {}

rx::store!(pub fn self_assignable_role_editor() -> SelfAssignableRoleEditorStore = SelfAssignableRoleEditorStore::default(););
