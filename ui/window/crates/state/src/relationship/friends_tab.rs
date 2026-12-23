// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/state/FriendsTab.ts

use rx::Obs;

/// The pages of the friends list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendsTab {
    Online,
    All,
    Pending,
    Add,
}

#[derive(Default)]
pub struct FriendsTabStore {
    pending_tab: Obs<Option<FriendsTab>>,
}

impl FriendsTabStore {
    pub fn pending_tab(&self) -> Option<FriendsTab> {
        self.pending_tab.get()
    }

    pub fn set_tab(&self, tab: FriendsTab) {
        self.pending_tab.set(Some(tab));
    }

    pub fn consume_tab(&self) -> Option<FriendsTab> {
        let tab = self.pending_tab.get();
        self.pending_tab.set(None);
        tab
    }
}

rx::store!(pub fn friends_tab() -> FriendsTabStore = FriendsTabStore::default(););
