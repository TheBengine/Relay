// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberSearch.ts

#[derive(Default)]
pub struct MemberSearchStore {}

rx::store!(pub fn member_search() -> MemberSearchStore = MemberSearchStore::default(););
