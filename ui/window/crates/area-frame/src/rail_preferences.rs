// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/SidebarPreferences.ts and features/guild/state/GuildFolderExpanded.ts

use host::synced::preferences::SidebarPreferences as Sent;
use host::synced::{field, synced_field};
use rx::{Obs, ObsSet};

pub struct SidebarPreferencesStore {
    pub inline_dms_collapsed: Obs<bool>,
    pub show_collapsed_unread_dms_badge: Obs<bool>,
    pub show_incoming_friend_request_badge: Obs<bool>,
}
impl SidebarPreferencesStore {
    pub fn toggle_inline_dms_collapsed(&self) {
        self.inline_dms_collapsed.set(!self.inline_dms_collapsed.get_untracked());
    }
}

/// The folders of the rail that are open; not sent to other computers.
#[derive(Default)]
pub struct GuildFolderExpandedStore {
    expanded_folder_ids: ObsSet<i64>,
}
impl GuildFolderExpandedStore {
    pub fn is_expanded(&self, folder: i64) -> bool {
        self.expanded_folder_ids.contains(&folder)
    }
    pub fn expanded_folder_ids(&self) -> Vec<i64> {
        self.expanded_folder_ids.values()
    }
    pub fn toggle_expanded(&self, folder: i64) {
        if !self.expanded_folder_ids.remove(&folder) {
            self.expanded_folder_ids.insert(folder);
        }
    }
}

rx::store! {
    pub fn sidebar_preferences() -> SidebarPreferencesStore = SidebarPreferencesStore {
        inline_dms_collapsed: Obs::new(false),
        show_collapsed_unread_dms_badge: Obs::new(true),
        show_incoming_friend_request_badge: Obs::new(true),
    };
}
rx::store!(pub fn guild_folder_expanded() -> GuildFolderExpandedStore = GuildFolderExpandedStore::default(););

/// Once, when the storage can be read.
pub fn start() {
    let to_message = |store: &SidebarPreferencesStore| Sent {
        inline_dms_collapsed: store.inline_dms_collapsed.get(),
        // Only what differs from the usual is sent.
        show_collapsed_unread_dms_badge: Some(store.show_collapsed_unread_dms_badge.get()).filter(|shown| !shown),
        show_incoming_friend_request_badge: Some(store.show_incoming_friend_request_badge.get()).filter(|shown| !shown),
        ..Default::default()
    };
    let apply_message = |store: &SidebarPreferencesStore, sent: &Sent| {
        store.inline_dms_collapsed.set(sent.inline_dms_collapsed);
        store.show_collapsed_unread_dms_badge.set(sent.show_collapsed_unread_dms_badge.unwrap_or(true));
        store.show_incoming_friend_request_badge.set(sent.show_incoming_friend_request_badge.unwrap_or(true));
    };
    synced_field(field::SIDEBAR, sidebar_preferences(), to_message, apply_message).start();
    host::storage::persist("GuildFolderExpanded")
        .field("expandedFolderIds", &guild_folder_expanded().expanded_folder_ids)
        .start();
}
