// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/EmojiStickerLayout.ts

use host::synced::preferences::EmojiStickerLayoutSettings;
use host::synced::{field, synced_field};
use rx::Obs;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmojiLayout {
    #[default]
    List,
    Grid,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StickerViewMode {
    #[default]
    Cozy,
    Compact,
}

/// How the lists of emojis and stickers in a community's settings look.
#[derive(Default)]
pub struct EmojiStickerLayoutStore {
    emoji_layout: Obs<EmojiLayout>,
    sticker_view_mode: Obs<StickerViewMode>,
}

rx::store!(pub fn emoji_sticker_layout() -> EmojiStickerLayoutStore = EmojiStickerLayoutStore::default(););

impl EmojiStickerLayoutStore {
    pub fn get_emoji_layout(&self) -> EmojiLayout {
        self.emoji_layout.get()
    }
    pub fn get_sticker_view_mode(&self) -> StickerViewMode {
        self.sticker_view_mode.get()
    }
    pub fn set_sticker_view_mode(&self, mode: StickerViewMode) {
        self.sticker_view_mode.set(mode);
    }

    fn to_message(&self) -> EmojiStickerLayoutSettings {
        use host::synced::preferences::{EmojiPickerLayout, StickerPickerViewMode};
        EmojiStickerLayoutSettings {
            emoji_layout: match self.emoji_layout.get() {
                EmojiLayout::List => EmojiPickerLayout::LIST,
                EmojiLayout::Grid => EmojiPickerLayout::GRID,
            },
            sticker_view_mode: match self.sticker_view_mode.get() {
                StickerViewMode::Cozy => StickerPickerViewMode::COZY,
                StickerViewMode::Compact => StickerPickerViewMode::COMPACT,
            },
            ..Default::default()
        }
    }

    fn apply_message(&self, message: &EmojiStickerLayoutSettings) {
        use host::synced::preferences::{EmojiPickerLayout, StickerPickerViewMode};
        match message.emoji_layout {
            EmojiPickerLayout::LIST => self.emoji_layout.set(EmojiLayout::List),
            EmojiPickerLayout::GRID => self.emoji_layout.set(EmojiLayout::Grid),
            _ => {}
        }
        match message.sticker_view_mode {
            StickerPickerViewMode::COZY => self.sticker_view_mode.set(StickerViewMode::Cozy),
            StickerPickerViewMode::COMPACT => self.sticker_view_mode.set(StickerViewMode::Compact),
            _ => {}
        }
    }
}

pub fn start() {
    let store = emoji_sticker_layout();
    let (to_message, apply_message) = (EmojiStickerLayoutStore::to_message, EmojiStickerLayoutStore::apply_message);
    synced_field(field::EMOJI_STICKER_LAYOUT, store, to_message, apply_message).start();
}
