// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageReactions.ts

use super::counted_set_manager::{CountedEntry, CountedItem, CountedRecord, CountedSetManager};
use crate::User;
use base::wire::{Field, Reaction, ReactionEmoji};
use base::{Id, Str};
use rx::Disposer;
use std::ops::Deref;
use std::rc::Rc;

pub use super::counted_set_manager::{FetchMode, FetchStatus};
pub use super::reaction_users_state_machine::FetchSuccess;

impl CountedItem for ReactionEmoji {
    type Wire = Reaction;
    fn key_of(&self) -> Str {
        match self.id.value() {
            Some(id) => format!("{id}:{}", self.name).into(),
            None => format!(":{}", self.name).into(),
        }
    }
    fn same(&self, other: &Self) -> bool {
        self.id.value() == other.id.value() && self.name == other.name
    }
    fn to_wire(record: &CountedRecord<Self>) -> Reaction {
        let me = if record.me { Field::Is(true) } else { Field::Absent };
        Reaction { emoji: record.item.clone(), count: record.count, me, ..Default::default() }
    }
}

#[derive(Default)]
pub struct MessageReactionsStore {
    reactions: CountedSetManager<ReactionEmoji>,
}

/// `extends CountedSetManager`.
impl Deref for MessageReactionsStore {
    type Target = CountedSetManager<ReactionEmoji>;
    fn deref(&self) -> &Self::Target {
        &self.reactions
    }
}

impl MessageReactionsStore {
    pub fn get_message_reactions(&self, message_id: Id) -> Rc<[Reaction]> {
        self.get_items(message_id)
    }

    pub fn hydrate_message_reactions(&self, message_id: Id, reactions: &[Reaction]) {
        let entry = |reaction: &Reaction| CountedEntry {
            item: reaction.emoji.clone(),
            count: reaction.count,
            me: reaction.me.cloned().filter(|me| *me),
        };
        self.hydrate(message_id, &reactions.iter().map(entry).collect::<Vec<_>>());
    }

    /// `is_current_user`: `None` finds it out.
    pub fn handle_reaction_add(&self, message_id: Id, user_id: Id, emoji: &ReactionEmoji, is_current_user: Option<bool>) {
        self.handle_add(message_id, Some(user_id), emoji, is_current_user);
    }

    pub fn handle_reaction_remove(&self, message_id: Id, user_id: Id, emoji: &ReactionEmoji, is_current_user: Option<bool>) {
        self.handle_remove(message_id, Some(user_id), emoji, is_current_user);
    }

    pub fn handle_reaction_remove_all(&self, message_id: Id) {
        self.handle_remove_all(message_id);
    }

    pub fn handle_reaction_remove_emoji(&self, message_id: Id, emoji: &ReactionEmoji) {
        self.handle_remove_item(message_id, emoji);
    }

    pub fn get_reactions(&self, message_id: Id, emoji: &ReactionEmoji) -> Rc<[Rc<User>]> {
        self.get_users(message_id, emoji)
    }

    pub fn get_reaction_version(&self, message_id: Id, emoji: &ReactionEmoji) -> u32 {
        self.get_users_version(message_id, emoji)
    }

    pub fn subscribe_reaction(&'static self, message_id: Id, emoji: &ReactionEmoji, listener: impl Fn() + 'static) -> Disposer {
        self.subscribe_item(message_id, emoji, listener)
    }
}

rx::store!(pub fn message_reactions() -> MessageReactionsStore = MessageReactionsStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_reacted() {
        let store = message_reactions();
        let (message, emoji) = (Id(10), ReactionEmoji { name: "x".into(), ..Default::default() });
        store.hydrate_message_reactions(message, &[Reaction { emoji: emoji.clone(), count: 2, ..Default::default() }]);
        let told = Rc::new(std::cell::Cell::new(0));
        let count = told.clone();
        let _told = store.subscribe_message(message, move || count.set(count.get() + 1));
        let first = store.handle_fetch_pending(message, &emoji);
        store.handle_reaction_remove_emoji(message, &emoji);
        assert_eq!((store.get_items(message).len(), told.get()), (0, 1));
        let second = store.handle_fetch_pending(message, &emoji);
        assert!(second > first, "a retired request keeps its number");
        let people = [base::wire::User { id: Id(5), ..Default::default() }];
        let page = |request_id| FetchSuccess {
            mode: FetchMode::Replace,
            users: &people,
            requested_limit: Some(1),
            response_has_more: None,
            total_count: None,
            request_id: Some(request_id),
            next_after: None,
        };
        store.handle_fetch_success(message, &emoji, page(first));
        assert_eq!(store.get_fetch_status(message, &emoji), FetchStatus::Pending);
        store.handle_fetch_success(message, &emoji, page(second));
        assert_eq!((store.get_reactions(message, &emoji).len(), store.get_has_more(message, &emoji)), (1, true));
    }
}
