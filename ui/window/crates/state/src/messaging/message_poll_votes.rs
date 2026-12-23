// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagePollVotes.ts

use base::wire::{PollAnswerCount, PollResults};
use base::Id;
use std::rc::Rc;

#[derive(Default)]
pub struct MessagePollVotesStore {}

impl MessagePollVotesStore {
    pub fn get_items(&self, _message: Id) -> Rc<[PollAnswerCount]> {
        Rc::default()
    }
    pub fn hydrate_results(&self, _message: Id, _results: Option<&PollResults>) {}
}

rx::store!(pub fn message_poll_votes() -> MessagePollVotesStore = MessagePollVotesStore::default(););
