// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberPendingEdits.ts

#[derive(Default)]
pub struct MemberPendingEditsStore {}

rx::store!(pub fn member_pending_edits() -> MemberPendingEditsStore = MemberPendingEditsStore::default(););
