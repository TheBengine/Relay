// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberSidebar.ts

#[derive(Default)]
pub struct MemberSidebarStore {}

rx::store!(pub fn member_sidebar() -> MemberSidebarStore = MemberSidebarStore::default(););
