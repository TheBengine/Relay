// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/HiddenGuildListButtons.ts

use host::synced::{field, preferences, synced_field};
use rx::Obs;

#[derive(Default)]
pub struct HiddenGuildListButtonsStore {
    download_button_hidden: Obs<bool>,
    help_button_hidden: Obs<bool>,
}

impl HiddenGuildListButtonsStore {
    pub fn download_button_hidden(&self) -> bool {
        self.download_button_hidden.get()
    }

    pub fn help_button_hidden(&self) -> bool {
        self.help_button_hidden.get()
    }

    pub fn hide_download_button(&self) {
        self.download_button_hidden.set(true);
    }

    pub fn show_download_button(&self) {
        self.download_button_hidden.set(false);
    }

    pub fn hide_help_button(&self) {
        self.help_button_hidden.set(true);
    }

    pub fn show_help_button(&self) {
        self.help_button_hidden.set(false);
    }
}

pub fn start() {
    synced_field(
        field::HIDDEN_GUILD_BUTTONS,
        hidden_guild_list_buttons(),
        |store| preferences::HiddenGuildListButtons {
            download_button: store.download_button_hidden.get(),
            help_button: store.help_button_hidden.get(),
            ..Default::default()
        },
        |store, message| {
            store.download_button_hidden.set(message.download_button);
            store.help_button_hidden.set(message.help_button);
        },
    )
    .start();
}

rx::store!(pub fn hidden_guild_list_buttons() -> HiddenGuildListButtonsStore = HiddenGuildListButtonsStore::default(););
