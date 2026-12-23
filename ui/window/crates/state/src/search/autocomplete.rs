// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/Autocomplete.ts

use base::Id;
use host::log::Logger;
use rx::Obs;

const LOGGER: Logger = Logger::new("Autocomplete");

#[derive(Default)]
pub struct AutocompleteStore {
    highlight_channel_id: Obs<Option<Id>>,
}

impl AutocompleteStore {
    pub fn highlight_channel_id(&self) -> Option<Id> {
        self.highlight_channel_id.get()
    }
    pub fn highlight_channel(&self, channel_id: Id) {
        if self.highlight_channel_id.get_untracked() == Some(channel_id) {
            return;
        }
        self.highlight_channel_id.set(Some(channel_id));
        LOGGER.debug(format!("Highlighted channel: {channel_id}"));
    }
    pub fn highlight_channel_clear(&self) {
        if self.highlight_channel_id.get_untracked().is_none() {
            return;
        }
        self.highlight_channel_id.set(None);
        LOGGER.debug("Cleared channel highlight");
    }
}

rx::store!(pub fn autocomplete() -> AutocompleteStore = AutocompleteStore::default(););
