// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/StickerPicker.ts

#[derive(Default)]
pub struct StickerPickerStore {}

rx::store!(pub fn sticker_picker() -> StickerPickerStore = StickerPickerStore::default(););
