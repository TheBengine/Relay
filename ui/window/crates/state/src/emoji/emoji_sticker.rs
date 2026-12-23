// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/EmojiSticker.ts

#[derive(Default)]
pub struct EmojiStickerStore {}

rx::store!(pub fn emoji_sticker() -> EmojiStickerStore = EmojiStickerStore::default(););
