// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/TextualPreview.ts

use host::synced::{field, preferences::TextualPreviewSettings, synced_field};
use rx::Obs;

#[derive(Default)]
pub struct TextualPreviewStore {
    wrap_text: Obs<bool>,
}

impl TextualPreviewStore {
    pub fn wrap_text(&self) -> bool {
        self.wrap_text.get()
    }
    pub fn toggle_wrap_text(&self) {
        self.wrap_text.set(!rx::untracked(|| self.wrap_text.get()));
    }
}

rx::store!(pub fn textual_preview() -> TextualPreviewStore = TextualPreviewStore::default(););

pub fn start() {
    synced_field(
        field::TEXTUAL_PREVIEW,
        textual_preview(),
        |store| TextualPreviewSettings { wrap_text: store.wrap_text(), ..Default::default() },
        |store, message| store.wrap_text.set(message.wrap_text),
    )
    .start();
}
