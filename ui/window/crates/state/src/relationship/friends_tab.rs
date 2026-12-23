// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/state/FriendsTab.ts

#[derive(Default)]
pub struct FriendsTabStore {}

rx::store!(pub fn friends_tab() -> FriendsTabStore = FriendsTabStore::default(););
