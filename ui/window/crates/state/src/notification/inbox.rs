// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/inbox/state/Inbox.ts

use host::log::Logger;
use rx::Obs;
use serde::{Deserialize, Serialize};

const LOGGER: Logger = Logger::new("Inbox");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InboxTab {
    #[default]
    Bookmarks,
    Mentions,
    UnreadChannels,
}

#[derive(Default)]
pub struct InboxStore {
    selected_tab: Obs<InboxTab>,
    has_auto_opened_bookmarks_popout_for_first_save: Obs<bool>,
    skip_mark_all_as_read_confirmation: Obs<bool>,
}

impl InboxStore {
    pub fn selected_tab(&self) -> InboxTab {
        self.selected_tab.get()
    }
    pub fn skip_mark_all_as_read_confirmation(&self) -> bool {
        self.skip_mark_all_as_read_confirmation.get()
    }
    pub fn set_skip_mark_all_as_read_confirmation(&self, value: bool) {
        self.skip_mark_all_as_read_confirmation.set(value);
    }
    pub fn set_tab(&self, tab: InboxTab) {
        if self.selected_tab.get_untracked() != tab {
            self.selected_tab.set(tab);
            LOGGER.debug(format!("Set inbox tab to: {tab:?}"));
        }
    }
    pub fn should_auto_open_bookmarks_popout_for_first_save(&self) -> bool {
        !self.has_auto_opened_bookmarks_popout_for_first_save.get()
    }
    pub fn mark_bookmarks_popout_auto_opened_for_first_save(&self) {
        self.has_auto_opened_bookmarks_popout_for_first_save.set(true);
    }
}

rx::store!(pub fn inbox() -> InboxStore = InboxStore::default(););

pub fn start() {
    let store = inbox();
    host::storage::persist("Inbox")
        .field("selectedTab", &store.selected_tab)
        .field("hasAutoOpenedBookmarksPopoutForFirstSave", &store.has_auto_opened_bookmarks_popout_for_first_save)
        .field("skipMarkAllAsReadConfirmation", &store.skip_mark_all_as_read_confirmation)
        .start();
}
