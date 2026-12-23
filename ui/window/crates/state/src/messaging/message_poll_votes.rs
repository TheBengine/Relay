// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagePollVotes.ts

use super::counted_set_manager::{CountedEntry, CountedItem, CountedRecord, CountedSetManager};
use base::wire::{Field, PollAnswerCount, PollResults};
use base::{Id, Str};
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::ops::Deref;

/// The id of an answer.
impl CountedItem for u32 {
    type Wire = PollAnswerCount;
    fn key_of(&self) -> Str {
        self.to_string().into()
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
    fn to_wire(record: &CountedRecord<Self>) -> PollAnswerCount {
        PollAnswerCount { id: record.item, count: record.count, me_voted: Field::Is(record.me) }
    }
}

#[derive(Default)]
pub struct MessagePollVotesStore {
    votes: CountedSetManager<u32>,
    pending_own_votes: RefCell<FxHashMap<Id, u32>>,
    deferred_own_votes: RefCell<FxHashMap<Id, Vec<u32>>>,
}

/// `extends CountedSetManager`.
impl Deref for MessagePollVotesStore {
    type Target = CountedSetManager<u32>;
    fn deref(&self) -> &Self::Target {
        &self.votes
    }
}

impl MessagePollVotesStore {
    pub fn hydrate_results(&self, message_id: Id, results: Option<&PollResults>) {
        let Some(results) = results else { return };
        let entry = |answer: &PollAnswerCount| CountedEntry { item: answer.id, count: answer.count, me: answer.me_voted.cloned() };
        self.hydrate(message_id, &results.answer_counts.iter().map(entry).collect::<Vec<_>>());
    }

    pub fn begin_own_vote(&self, message_id: Id) {
        *self.pending_own_votes.borrow_mut().entry(message_id).or_default() += 1;
    }

    pub fn end_own_vote(&self, message_id: Id) {
        {
            let mut all = self.pending_own_votes.borrow_mut();
            let pending = all.get(&message_id).copied().unwrap_or(0).saturating_sub(1);
            if pending > 0 {
                all.insert(message_id, pending);
                return;
            }
            all.remove(&message_id);
        }
        let deferred = self.deferred_own_votes.borrow_mut().remove(&message_id);
        if let Some(deferred) = deferred {
            self.set_mine(message_id, &deferred);
        }
    }

    pub fn handle_own_votes_update(&self, message_id: Id, answer_ids: &[u32]) {
        if self.pending_own_votes.borrow().contains_key(&message_id) {
            self.deferred_own_votes.borrow_mut().insert(message_id, answer_ids.to_vec());
            return;
        }
        self.set_mine(message_id, answer_ids);
    }

    pub fn handle_gateway_ready(&self) {
        self.deferred_own_votes.take();
        self.votes.handle_gateway_ready();
    }

    pub fn get_voted_answer_ids(&self, message_id: Id) -> Vec<u32> {
        self.get_items(message_id).iter().filter(|answer| answer.me_voted.or(false)).map(|answer| answer.id).collect()
    }
}

rx::store!(pub fn message_poll_votes() -> MessagePollVotesStore = MessagePollVotesStore::default(););
