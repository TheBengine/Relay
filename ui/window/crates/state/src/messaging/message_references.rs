// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageReferences.ts

//! The messages that others answer: what is known of them, and which are deleted.

use super::messaging_message::{Message, MessageOptions};
use crate::messaging_messages;
use base::constants::channel_constants::{message_flags, message_reference_types};
use base::wire;
use base::Id;
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashMap};
use rx::{ObsMap, ObsSet};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum MessageReferenceState {
    Loaded(Rc<Message>),
    NotLoaded,
    Deleted,
}

const MAX_DELETED_MESSAGE_IDS: usize = 10_000;

/// Channel and message.
type Key = (Id, Id);

#[derive(Default)]
pub struct MessageReferencesStore {
    deleted_message_ids: ObsSet<Key>,
    /// The one deleted longest ago first; may name one twice, then the later place counts.
    deleted_order: RefCell<VecDeque<Key>>,
    cached_messages: ObsMap<Key, Rc<Message>>,
    reference_versions: ObsMap<Key, u32>,
    /// Who answers it: message and its channel.
    referenced_by: RefCell<FxHashMap<Key, IndexMap<Id, Id, FxBuildHasher>>>,
    /// What a message answers.
    referencing: RefCell<FxHashMap<Id, Key>>,
}

fn resolvable_reference_message_id(message: &wire::Message) -> Option<Id> {
    let reference = message.message_reference.value()?;
    let is_reply = reference.r#type.value() == Some(&message_reference_types::DEFAULT);
    let is_crosspost = message.flags.or(0) & message_flags::IS_CROSSPOST != 0;
    reference.message_id.cloned().filter(|_| is_reply && !is_crosspost)
}

fn reference_key(message: &wire::Message) -> Option<Key> {
    let channel_id = message.message_reference.value().map_or(message.channel_id, |reference| reference.channel_id);
    Some((channel_id, resolvable_reference_message_id(message)?))
}

impl MessageReferencesStore {
    fn record_deleted_message(&self, key: Key) {
        self.deleted_message_ids.insert(key);
        let mut order = self.deleted_order.borrow_mut();
        order.retain(|known| *known != key);
        order.push_back(key);
        while order.len() > MAX_DELETED_MESSAGE_IDS {
            let Some(oldest) = order.pop_front() else { break };
            self.deleted_message_ids.remove(&oldest);
        }
    }

    fn forget_deleted_message(&self, key: Key) {
        self.deleted_message_ids.remove(&key);
        self.deleted_order.borrow_mut().retain(|known| *known != key);
    }

    fn bump_reference_version(&self, key: Key) {
        let version = rx::untracked(|| self.reference_versions.get(&key)).unwrap_or(0);
        self.reference_versions.insert(key, version.wrapping_add(1));
    }

    fn set_cached_message(&self, key: Key, message: &wire::Message) {
        let options = MessageOptions { preserve_missing_reactions: true, ..Default::default() };
        let next = Rc::new(Message::with_options(message, options));
        if self.deleted_message_ids.contains(&key) {
            self.forget_deleted_message(key);
        } else if self.cached_messages.get(&key).is_some_and(|current| current == next) {
            return;
        }
        self.cached_messages.insert(key, next);
        self.bump_reference_version(key);
    }

    fn mark_reference_deleted(&self, key: Key) {
        if self.deleted_message_ids.contains(&key) && !self.cached_messages.contains(&key) {
            return;
        }
        self.record_deleted_message(key);
        self.cached_messages.remove(&key);
        self.bump_reference_version(key);
    }

    fn handle_referenced_message_update(&self, message: &wire::Message) {
        let key = (message.channel_id, message.id);
        let cached = self.cached_messages.get(&key);
        if cached.is_none() && !self.referenced_by.borrow().contains_key(&key) {
            return;
        }
        if let Some(current) = cached {
            let next = current.with_updates(message);
            if *current != next {
                self.cached_messages.insert(key, Rc::new(next));
            }
        }
        self.bump_reference_version(key);
    }

    fn add_reference(&self, key: Key, referencing_channel_id: Id, referencing_message_id: Id) {
        self.referenced_by.borrow_mut().entry(key).or_default().insert(referencing_message_id, referencing_channel_id);
        self.referencing.borrow_mut().insert(referencing_message_id, key);
    }

    fn remove_reference(&self, key: Key, referencing_message_id: Id) {
        let is_last = {
            let mut all = self.referenced_by.borrow_mut();
            all.get_mut(&key).is_some_and(|references| {
                references.shift_remove(&referencing_message_id);
                references.is_empty()
            }) && all.remove(&key).is_some()
        };
        if is_last {
            self.cached_messages.remove(&key);
            self.reference_versions.remove(&key);
        }
        self.referencing.borrow_mut().remove(&referencing_message_id);
    }

    fn resolve_reference_target(&self, message: &wire::Message) {
        let Some(key) = reference_key(message) else { return };
        self.add_reference(key, message.channel_id, message.id);
        match message.referenced_message.value() {
            Some(referenced) => self.set_cached_message(key, referenced),
            None if message.referenced_message.is_present() => self.mark_reference_deleted(key),
            None => {}
        }
    }

    pub fn handle_message_create(&self, message: &wire::Message, _optimistic: bool) {
        rx::batch(|| self.resolve_reference_target(message));
    }

    pub fn handle_message_delete(&self, channel_id: Id, message_id: Id) {
        rx::batch(|| {
            let key = (channel_id, message_id);
            self.record_deleted_message(key);
            self.cached_messages.remove(&key);
            self.reference_versions.remove(&key);
            let referenced_by = self.referenced_by.borrow_mut().remove(&key);
            for (referencing_message_id, referencing_channel_id) in referenced_by.into_iter().flatten() {
                messaging_messages().clear_referenced_message(referencing_channel_id, referencing_message_id);
            }
            let referenced = self.referencing.borrow().get(&message_id).copied();
            if let Some(referenced) = referenced {
                self.remove_reference(referenced, message_id);
            }
        });
    }

    pub fn handle_message_delete_bulk(&self, channel_id: Id, message_ids: &[Id]) {
        rx::batch(|| message_ids.iter().for_each(|id| self.handle_message_delete(channel_id, *id)));
    }

    pub fn handle_messages_fetch_success(&self, messages: &[wire::Message]) {
        rx::batch(|| messages.iter().for_each(|message| self.resolve_reference_target(message)));
    }

    /// `message` may hold only what changed.
    pub fn handle_message_update(&self, message: &wire::Message) {
        rx::batch(|| {
            self.handle_referenced_message_update(message);
            if message.message_reference.is_absent() && message.referenced_message.is_absent() {
                return;
            }
            let previous = self.referencing.borrow().get(&message.id).copied();
            let next = reference_key(message);
            if let Some(previous) = previous.filter(|previous| Some(*previous) != next) {
                self.remove_reference(previous, message.id);
            }
            self.resolve_reference_target(message);
        });
    }

    pub fn get_message_reference(&self, channel_id: Id, message_id: Id) -> MessageReferenceState {
        let key = (channel_id, message_id);
        self.reference_versions.get(&key);
        if self.deleted_message_ids.contains(&key) {
            return MessageReferenceState::Deleted;
        }
        let known = self.cached_messages.get(&key).or_else(|| messaging_messages().get_message(channel_id, message_id));
        known.map_or(MessageReferenceState::NotLoaded, MessageReferenceState::Loaded)
    }

    pub fn reset(&self) {
        rx::batch(|| {
            self.deleted_message_ids.clear();
            self.deleted_order.take();
            self.cached_messages.clear();
            self.reference_versions.clear();
            self.referenced_by.take();
            self.referencing.take();
        });
    }
}

rx::store!(pub fn message_references() -> MessageReferencesStore = MessageReferencesStore::default(););

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::Field;

    fn reply(id: u64, to: u64, referenced: Field<Box<wire::Message>>) -> wire::Message {
        let reference = wire::MessageReference {
            message_id: Field::Is(Id(to)),
            channel_id: Id(1),
            r#type: Field::Is(message_reference_types::DEFAULT),
            ..Default::default()
        };
        wire::Message {
            id: Id(id),
            channel_id: Id(1),
            message_reference: Field::Is(reference),
            referenced_message: referenced,
            ..Default::default()
        }
    }

    #[test]
    fn what_an_answer_answers() {
        let store = message_references();
        let get = |id| store.get_message_reference(Id(1), Id(id));
        let answered = wire::Message { id: Id(5), channel_id: Id(1), content: Field::Is("a".into()), ..Default::default() };
        store.handle_message_create(&reply(6, 5, Field::Is(Box::new(answered.clone()))), false);
        assert!(matches!(get(5), MessageReferenceState::Loaded(message) if message.content == "a"));
        store.handle_message_update(&wire::Message { content: Field::Is("b".into()), ..answered });
        assert!(matches!(get(5), MessageReferenceState::Loaded(message) if message.content == "b"));
        store.handle_messages_fetch_success(&[reply(8, 7, Field::Null), reply(9, 4, Field::Absent)]);
        assert_eq!((get(7), get(4)), (MessageReferenceState::Deleted, MessageReferenceState::NotLoaded));
        store.handle_message_delete(Id(1), Id(6));
        assert_eq!(get(5), MessageReferenceState::NotLoaded); // nobody answers it any longer
        store.handle_message_delete(Id(1), Id(5));
        assert_eq!(get(5), MessageReferenceState::Deleted);
        store.reset();
    }
}
