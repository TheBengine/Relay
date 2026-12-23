// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelChatReveal.ts

use base::Id;
use rx::Obs;

#[derive(Default)]
pub struct ChannelChatRevealStore {
    channel_id: Obs<Option<Id>>,
}

impl ChannelChatRevealStore {
    pub fn channel_id(&self) -> Option<Id> {
        self.channel_id.get()
    }
    pub fn request(&self, channel_id: Id) {
        self.channel_id.set(Some(channel_id));
    }
    pub fn is_requested(&self, channel_id: Id) -> bool {
        self.channel_id.get() == Some(channel_id)
    }
    pub fn consume(&self, channel_id: Id) {
        if self.channel_id.get_untracked() == Some(channel_id) {
            self.channel_id.set(None);
        }
    }
}

rx::store!(pub fn channel_chat_reveal() -> ChannelChatRevealStore = ChannelChatRevealStore::default(););
