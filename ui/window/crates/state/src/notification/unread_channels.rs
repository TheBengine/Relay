// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/UnreadChannels.ts

//! Which channels are folded in the unread tab of the inbox; the account keeps it.

use crate::threads::thread_action_rules::is_sync_excluded_channel_id;
use base::Id;
use host::synced::{field, preferences::UnreadChannelsState, synced_field};
use rx::{untracked, Obs};

#[derive(Default)]
pub struct UnreadChannelsStore {
    collapsed_channel_ids: Obs<Vec<Id>>,
}

rx::store!(pub fn unread_channels() -> UnreadChannelsStore = UnreadChannelsStore::default(););

impl UnreadChannelsStore {
    pub fn is_collapsed(&self, channel_id: Id) -> bool {
        self.collapsed_channel_ids.with(|ids| ids.contains(&channel_id))
    }

    pub fn set_collapsed(&self, channel_id: Id, collapsed: bool) {
        if untracked(|| is_sync_excluded_channel_id(Some(channel_id))) {
            return;
        }
        let mut next = self.collapsed_channel_ids.get_untracked();
        if !collapsed {
            next.retain(|id| *id != channel_id);
        } else if !next.contains(&channel_id) {
            next.push(channel_id);
        }
        self.collapsed_channel_ids.set(next);
    }

    pub fn toggle_collapsed(&self, channel_id: Id) {
        self.set_collapsed(channel_id, !untracked(|| self.is_collapsed(channel_id)));
    }

    fn to_message(&self) -> UnreadChannelsState {
        let collapsed_channel_ids = self.collapsed_channel_ids.with(|ids| ids.iter().map(|id| id.to_string().into()).collect());
        UnreadChannelsState { collapsed_channel_ids, ..Default::default() }
    }

    fn apply_message(&self, message: &UnreadChannelsState) {
        self.collapsed_channel_ids.set(message.collapsed_channel_ids.iter().filter_map(|id| id.parse().ok()).collect());
    }
}

pub fn start() {
    synced_field(
        field::UNREAD_CHANNELS,
        unread_channels(),
        UnreadChannelsStore::to_message,
        UnreadChannelsStore::apply_message,
    )
    .start();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_and_keeps() {
        let store = UnreadChannelsStore::default();
        store.toggle_collapsed(Id(1));
        store.set_collapsed(Id(2), true);
        store.set_collapsed(Id(2), true);
        store.toggle_collapsed(Id(1));
        assert_eq!(store.collapsed_channel_ids.get_untracked(), [Id(2)]);
        let message = store.to_message();
        let (to, apply) = (UnreadChannelsStore::to_message, UnreadChannelsStore::apply_message);
        assert!(host::synced::verify_roundtrip_stability(&store, to, apply, &message));
    }
}
