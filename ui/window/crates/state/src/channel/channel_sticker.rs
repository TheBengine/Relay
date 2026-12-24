// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelSticker.ts

use base::Id;
use rx::ObsMap;
use std::rc::Rc;

pub type Sticker = base::wire::Sticker;

/// The sticker that goes along with the next message of a channel.
#[derive(Default)]
pub struct ChannelStickerStore {
    pending_stickers: ObsMap<Id, Rc<Sticker>>,
}

impl ChannelStickerStore {
    pub fn set_pending_sticker(&self, channel_id: Id, sticker: Rc<Sticker>) {
        self.pending_stickers.insert_always(channel_id, sticker);
    }
    pub fn remove_pending_sticker(&self, channel_id: Id) {
        self.pending_stickers.remove(&channel_id);
    }
    pub fn clear_pending_sticker_on_message_send(&self, channel_id: Id) {
        self.pending_stickers.remove(&channel_id);
    }
    pub fn get_pending_sticker(&self, channel_id: Id) -> Option<Rc<Sticker>> {
        self.pending_stickers.get(&channel_id)
    }
    pub fn reset(&self) {
        self.pending_stickers.clear();
    }
}

rx::store!(pub fn channel_sticker() -> ChannelStickerStore = ChannelStickerStore::default(););
