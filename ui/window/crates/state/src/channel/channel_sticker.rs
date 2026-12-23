// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelSticker.ts

#[derive(Default)]
pub struct ChannelStickerStore {}

rx::store!(pub fn channel_sticker() -> ChannelStickerStore = ChannelStickerStore::default(););
