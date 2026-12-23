// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageMemberLoadUtils.ts

use crate::Message;
use base::{wire, Id};

#[derive(Default)]
struct Found {
    user_ids: Vec<Id>,
    visited_message_ids: Vec<Id>,
}

impl Found {
    fn add(&mut self, user_id: Id) {
        if !self.user_ids.contains(&user_id) {
            self.user_ids.push(user_id);
        }
    }
    fn is_new(&mut self, message_id: Id) -> bool {
        let new = !self.visited_message_ids.contains(&message_id);
        if new {
            self.visited_message_ids.push(message_id);
        }
        new
    }
    fn add_snapshots(&mut self, snapshots: &[wire::MessageSnapshot]) {
        snapshots.iter().filter_map(|snapshot| snapshot.mentions.value()).flatten().for_each(|id| self.add(*id));
    }

    fn add_wire(&mut self, message: &wire::Message, current_user_id: Option<Id>) {
        if !self.is_new(message.id) {
            return;
        }
        let author = message.author.value().map(|author| author.id).filter(|id| Some(*id) != current_user_id);
        if let Some(author) = author.filter(|_| message.webhook_id.value().is_none()) {
            self.add(author);
        }
        message.mentions.value().into_iter().flatten().for_each(|user| self.add(user.id));
        self.add_snapshots(message.message_snapshots.value().map(Vec::as_slice).unwrap_or_default());
        if let Some(referenced) = message.referenced_message.value() {
            self.add_wire(referenced, current_user_id);
        }
    }

    fn add_model(&mut self, message: &Message, current_user_id: Option<Id>) {
        if !self.is_new(message.id) {
            return;
        }
        if message.webhook_id.is_none() && Some(message.author.id) != current_user_id {
            self.add(message.author.id);
        }
        message.mentions.iter().for_each(|user| self.add(user.id));
        self.add_snapshots(message.message_snapshots.as_deref().unwrap_or_default());
        if let Some(referenced) = &message.referenced_message {
            self.add_model(referenced, current_user_id);
        }
    }
}

/// Everybody a page of messages names: who wrote them, who is mentioned, also in what they answer.
pub fn collect_wire_message_guild_member_user_ids(messages: &[wire::Message], current_user_id: Option<Id>) -> Vec<Id> {
    let mut found = Found::default();
    messages.iter().for_each(|message| found.add_wire(message, current_user_id));
    found.user_ids
}

pub fn collect_message_model_guild_member_user_ids<'a>(
    messages: impl IntoIterator<Item = &'a Message>,
    current_user_id: Option<Id>,
) -> Vec<Id> {
    let mut found = Found::default();
    messages.into_iter().for_each(|message| found.add_model(message, current_user_id));
    found.user_ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn authors_and_mentions_once_and_not_oneself_as_author() {
        let user = |id: &str| json!({"id": id, "username": "u"});
        let messages: Vec<wire::Message> = serde_json::from_value(json!([
            {"id": "1", "channel_id": "9", "author": user("5"), "mentions": [user("6"), user("7")]},
            {"id": "2", "channel_id": "9", "author": user("7"),
                "referenced_message": {"id": "3", "channel_id": "9", "author": user("8"), "message_snapshots": [{"mentions": ["10"]}]}},
            {"id": "4", "channel_id": "9", "author": user("11"), "webhook_id": "11"},
        ])).unwrap();
        assert_eq!(collect_wire_message_guild_member_user_ids(&messages, Some(Id(5))), [6, 7, 8, 10].map(Id));
    }
}
