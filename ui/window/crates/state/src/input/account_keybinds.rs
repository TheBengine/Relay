// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/AccountKeybinds.ts

use super::input_keybind::{read_entries, CustomKeybindEntry};
use super::keybind_commands::KeybindCommand;
use host::storage::{keys, persist};
use rx::Obs;

/// Own shortcuts for changing between accounts, the same for every account.
#[derive(Default)]
pub struct AccountKeybindsStore {
    entries: Obs<Vec<CustomKeybindEntry>>,
}

rx::store!(pub fn account_keybinds() -> AccountKeybindsStore = AccountKeybindsStore::default(););

impl AccountKeybindsStore {
    pub(crate) fn start(&'static self) {
        persist(keys::ACCOUNT_KEYBINDS)
            .custom(
                "entries",
                || account_keybinds().entries.with(|entries| serde_json::to_string(entries).ok()),
                |json| {
                    let entries = read_entries(json)?;
                    account_keybinds().entries.set(entries.into_iter().filter(CustomKeybindEntry::is_account).collect());
                    Ok(())
                },
                || account_keybinds().reset(),
            )
            .sync_across_tabs()
            .start();
    }

    /// `validEntries`
    pub fn entries(&self) -> Vec<CustomKeybindEntry> {
        self.entries.get()
    }

    pub fn get(&self, id: &str) -> Option<CustomKeybindEntry> {
        self.entries.with(|entries| entries.iter().find(|entry| entry.id == id).cloned())
    }

    pub fn has_entry(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    pub fn has_entries_for_action(&self, action: KeybindCommand) -> bool {
        self.entries.with(|entries| entries.iter().any(|entry| entry.is_for(action)))
    }

    pub fn add(&self, entry: CustomKeybindEntry) {
        self.entries.update(|entries| entries.push(entry));
    }

    pub fn replace(&self, next: CustomKeybindEntry) {
        self.entries.update(|entries| {
            if let Some(entry) = entries.iter_mut().find(|entry| entry.id == next.id) {
                *entry = next;
            }
        });
    }

    pub fn remove(&self, id: &str) {
        self.entries.update(|entries| entries.retain(|entry| entry.id != id));
    }

    pub fn remove_where(&self, gone: impl Fn(&CustomKeybindEntry) -> bool) {
        self.entries.update(|entries| entries.retain(|entry| !gone(entry)));
    }

    pub fn adopt(&self, entries: Vec<CustomKeybindEntry>) {
        let known = rx::untracked(|| self.entries());
        let is_new = |entry: &CustomKeybindEntry| entry.is_account() && !known.iter().any(|known| known.action == entry.action);
        let adopted: Vec<_> = entries.into_iter().filter(is_new).collect();
        if !adopted.is_empty() {
            self.entries.update(|entries| entries.extend(adopted));
        }
    }

    pub fn reset(&self) {
        self.entries.set(Vec::new());
    }
}
