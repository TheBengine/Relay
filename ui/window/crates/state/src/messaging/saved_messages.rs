// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/SavedMessages.ts and messaging/models/SavedMessageEntry.ts

use super::messaging_message::{Message, MessageOptions};
use base::constants::limit_constants::SAVED_MESSAGES_PAGE_SIZE;
use base::{wire, Id};
use rx::Obs;
use serde::Deserialize;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Debug, Deserialize)]
pub struct SavedMessageEntryWire {
    pub id: Id,
    pub channel_id: Id,
    pub message_id: Id,
    /// `available` or `missing_permissions`
    pub status: base::Str,
    #[serde(default)]
    pub message: Option<wire::Message>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedMessageMissingEntry {
    pub id: Id,
    pub channel_id: Id,
    pub message_id: Id,
}

#[derive(Clone, Debug)]
pub struct SavedMessageEntry {
    pub id: Id,
    pub channel_id: Id,
    pub message_id: Id,
    pub is_available: bool,
    pub is_missing_permissions: bool,
    pub message: Option<Rc<Message>>,
}

fn record(message: &wire::Message) -> Rc<Message> {
    Rc::new(Message::with_options(message, MessageOptions { preserve_missing_reactions: true, ..Default::default() }))
}

impl SavedMessageEntry {
    pub fn from_response(response: &SavedMessageEntryWire) -> Self {
        Self {
            id: response.id,
            channel_id: response.channel_id,
            message_id: response.message_id,
            is_available: response.status == "available",
            is_missing_permissions: response.status == "missing_permissions",
            message: response.message.as_ref().map(record),
        }
    }

    pub fn to_missing_entry(&self) -> SavedMessageMissingEntry {
        SavedMessageMissingEntry { id: self.id, channel_id: self.channel_id, message_id: self.message_id }
    }
}

pub struct SavedMessagesStore {
    saved_messages: Obs<Rc<[Rc<Message>]>>,
    missing_saved_messages: Obs<Rc<[SavedMessageMissingEntry]>>,
    fetched: Obs<bool>,
    has_more: Obs<bool>,
    is_loading_more: Obs<bool>,
    cursor: Obs<Option<Id>>,
    fetch_generation: Cell<u32>,
}

impl Default for SavedMessagesStore {
    fn default() -> Self {
        Self {
            saved_messages: Obs::default(),
            missing_saved_messages: Obs::default(),
            fetched: Obs::new(false),
            has_more: Obs::new(true),
            is_loading_more: Obs::new(false),
            cursor: Obs::new(None),
            fetch_generation: Cell::new(0),
        }
    }
}

impl SavedMessagesStore {
    /// The newest first.
    pub fn saved_messages(&self) -> Rc<[Rc<Message>]> {
        self.saved_messages.get()
    }
    pub fn missing_saved_messages(&self) -> Rc<[SavedMessageMissingEntry]> {
        self.missing_saved_messages.get()
    }
    pub fn fetched(&self) -> bool {
        self.fetched.get()
    }
    pub fn is_saved(&self, message_id: Id) -> bool {
        self.saved_messages.with(|messages| messages.iter().any(|message| message.id == message_id))
            || self.missing_saved_messages.with(|entries| entries.iter().any(|entry| entry.id == message_id))
    }
    pub fn get_has_more(&self) -> bool {
        self.has_more.get()
    }
    pub fn get_is_loading_more(&self) -> bool {
        self.is_loading_more.get()
    }
    pub fn get_cursor(&self) -> Option<Id> {
        self.cursor.get()
    }

    /// `set_always`, as messages that show the same may still have other reactions.
    fn set_messages(&self, messages: impl IntoIterator<Item = Rc<Message>>) {
        self.saved_messages.set_always(messages.into_iter().collect());
    }

    fn next_generation(&self) -> u32 {
        self.fetch_generation.set(self.fetch_generation.get().wrapping_add(1));
        self.fetch_generation.get()
    }

    /// The number to hand back with the answer.
    pub fn handle_fetch_pending(&self) -> u32 {
        self.is_loading_more.set(true);
        self.next_generation()
    }

    pub fn fetch_success(&self, request_id: u32, entries: &[SavedMessageEntry], append: bool) {
        if request_id != self.fetch_generation.get() {
            return;
        }
        let available = entries.iter().filter(|entry| entry.is_available).filter_map(|entry| entry.message.clone());
        let missing = entries.iter().filter(|entry| entry.is_missing_permissions || entry.message.is_none());
        let missing = missing.map(SavedMessageEntry::to_missing_entry);
        let (mut messages, mut gone) = (Vec::new(), Vec::new());
        if append {
            messages = self.saved_messages.get_untracked().to_vec();
            gone = self.missing_saved_messages.get_untracked().to_vec();
        }
        let (known, known_gone) = (messages.len(), gone.len());
        for message in available {
            if !messages.iter().take(known).any(|other: &Rc<Message>| other.id == message.id) {
                messages.push(message);
            }
        }
        for entry in missing {
            if !gone.iter().take(known_gone).any(|other: &SavedMessageMissingEntry| other.id == entry.id) {
                gone.push(entry);
            }
        }
        messages.sort_by(|a, b| b.id.cmp(&a.id));
        rx::batch(|| {
            self.set_messages(messages);
            self.missing_saved_messages.set(gone.into());
            if let Some(last) = entries.last() {
                self.cursor.set(Some(last.message_id));
            }
            self.has_more.set(entries.len() == SAVED_MESSAGES_PAGE_SIZE as usize);
            self.is_loading_more.set(false);
            self.fetched.set(true);
        });
    }

    pub fn fetch_error(&self, request_id: u32, append: bool) {
        if request_id != self.fetch_generation.get() {
            return;
        }
        self.is_loading_more.set(false);
        if !append {
            self.reset();
        }
    }

    fn reset(&self) {
        rx::batch(|| {
            self.set_messages([]);
            self.missing_saved_messages.set(Rc::default());
            self.invalidate();
        });
    }

    fn invalidate(&self) {
        rx::batch(|| {
            self.fetched.set(false);
            self.has_more.set(true);
            self.is_loading_more.set(false);
            self.cursor.set(None);
        });
    }

    pub fn handle_gateway_ready(&self) {
        self.invalidate();
        self.next_generation();
    }

    pub fn handle_account_reset(&self) {
        self.reset();
        self.next_generation();
    }

    fn keep(&self, message: impl Fn(&Message) -> bool, missing: impl Fn(&SavedMessageMissingEntry) -> bool) {
        let messages = self.saved_messages.get_untracked();
        let entries = self.missing_saved_messages.get_untracked();
        rx::batch(|| {
            if !messages.iter().all(|known| message(known)) {
                self.set_messages(messages.iter().filter(|known| message(known)).cloned());
            }
            self.missing_saved_messages.set(entries.iter().filter(|entry| missing(entry)).copied().collect());
        });
    }

    pub fn handle_channel_delete(&self, channel: &wire::Channel) {
        self.keep(|message| message.channel_id != channel.id, |entry| entry.channel_id != channel.id);
    }

    fn update(&self, message_id: Id, updates: &wire::Message) {
        let messages = self.saved_messages.get_untracked();
        let Some(index) = messages.iter().position(|message| message.id == message_id) else { return };
        let mut messages = messages.to_vec();
        if let Some(message) = messages.get_mut(index) {
            *message = Rc::new(message.with_updates(updates));
        }
        self.set_messages(messages);
    }

    pub fn handle_message_update(&self, message: &wire::Message) {
        self.update(message.id, message);
    }

    pub fn handle_message_delete(&self, message_id: Id) {
        self.keep(|message| message.id != message_id, |entry| entry.id != message_id);
    }

    /// It was saved, here or in another window.
    pub fn handle_message_create(&self, message: &wire::Message) {
        self.keep(|_| true, |entry| entry.id != message.id);
        let messages = self.saved_messages.get_untracked();
        self.set_messages(std::iter::once(record(message)).chain(messages.iter().cloned()));
    }

    pub fn handle_message_reaction_change(&self, message_id: Id) {
        self.update(message_id, &wire::Message::default());
    }
}

rx::store!(pub fn saved_messages() -> SavedMessagesStore = SavedMessagesStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, message: bool) -> SavedMessageEntry {
        let wire = wire::Message { id: Id(id), channel_id: Id(1), ..Default::default() };
        SavedMessageEntry::from_response(&SavedMessageEntryWire {
            id: Id(id),
            channel_id: Id(1),
            message_id: Id(id),
            status: if message { "available" } else { "missing_permissions" }.into(),
            message: message.then_some(wire),
        })
    }

    #[test]
    fn pages() {
        let store = SavedMessagesStore::default();
        let old = store.handle_fetch_pending();
        let now = store.handle_fetch_pending();
        store.fetch_success(old, &[entry(9, true)], false);
        assert!(!store.fetched());
        store.fetch_success(now, &[entry(3, true), entry(5, true), entry(4, false)], false);
        store.fetch_success(now, &[entry(5, true), entry(4, false), entry(7, true)], true);
        let ids: Vec<u64> = store.saved_messages().iter().map(|message| message.id.0).collect();
        assert_eq!((ids, store.missing_saved_messages().len(), store.get_cursor()), (vec![7, 5, 3], 1, Some(Id(7))));
        assert!(store.is_saved(Id(4)) && !store.get_has_more());
        store.handle_message_delete(Id(5));
        assert!(!store.is_saved(Id(5)));
        store.fetch_error(now, false);
        assert!(store.saved_messages().is_empty() && store.get_has_more());
    }
}
