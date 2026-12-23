// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ChatInputSettings.ts

use host::synced::preferences::ChatInputSettings;
use host::synced::{field, synced_field};
use rx::Obs;

#[derive(Default)]
pub struct ChatInputSettingsStore {
    convert_emoticons: Obs<bool>,
    render_composer_as_plain_text: Obs<bool>,
}

rx::store!(pub fn chat_input_settings() -> ChatInputSettingsStore = ChatInputSettingsStore::default(););

impl ChatInputSettingsStore {
    pub fn convert_emoticons(&self) -> bool {
        self.convert_emoticons.get()
    }
    pub fn render_composer_as_plain_text(&self) -> bool {
        self.render_composer_as_plain_text.get()
    }
    pub fn set_convert_emoticons(&self, value: bool) {
        self.convert_emoticons.set(value);
    }
}

pub fn start() {
    synced_field(
        field::CHAT_INPUT,
        chat_input_settings(),
        |settings| ChatInputSettings { convert_emoticons: settings.convert_emoticons.get().then_some(true), ..Default::default() },
        |settings, message| settings.convert_emoticons.set(message.convert_emoticons.unwrap_or(false)),
    )
    .start();
}
