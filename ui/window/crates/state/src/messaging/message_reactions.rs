// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageReactions.ts

use base::wire::Reaction;
use base::Id;
use std::rc::Rc;

#[derive(Default)]
pub struct MessageReactionsStore {}

impl MessageReactionsStore {
    pub fn get_message_reactions(&self, _message: Id) -> Rc<[Reaction]> {
        Rc::default()
    }
    pub fn hydrate_message_reactions(&self, _message: Id, _reactions: &[Reaction]) {}
}

rx::store!(pub fn message_reactions() -> MessageReactionsStore = MessageReactionsStore::default(););
