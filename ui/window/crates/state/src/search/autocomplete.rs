// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/Autocomplete.ts

#[derive(Default)]
pub struct AutocompleteStore {}

rx::store!(pub fn autocomplete() -> AutocompleteStore = AutocompleteStore::default(););
