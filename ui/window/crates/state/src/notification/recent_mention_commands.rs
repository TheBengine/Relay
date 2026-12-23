// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/commands/RecentMentionCommands.ts

use crate::app::endpoints;
#[allow(unused_imports)]
use crate::channel::awaited::*;
use crate::mention_feed;
use crate::notification::mention_feed_filters::MentionFilters;
use crate::read_state::read_state_commands::{bulk_ack_entries, BulkAckEntry};
use crate::threads::thread_commands::load_threads_for_messages;
use crate::{thread_guilds, Message};
use base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
use base::{wire, Id};
use host::http::{self, Error};
use host::log::Logger;
use indexmap::IndexMap;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("Mentions");

async fn request_mentions(before: Option<Id>) -> Result<Vec<wire::Message>, Error> {
    let filters = mention_feed().get_filters();
    http::get(endpoints::USER_MENTIONS)
        .query("everyone", filters.include_everyone)
        .query("roles", filters.include_roles)
        .query("guilds", filters.include_guilds)
        .query_if("guild_id", mention_feed().scoped_guild_id())
        .query("limit", MAX_MESSAGES_PER_CHANNEL)
        .query_if("before", before)
        .send()
        .await
}

async fn run_mention_fetch(before: Option<Id>) -> Result<Vec<wire::Message>, Error> {
    let request_id = mention_feed().handle_fetch_pending();
    match request_mentions(before).await {
        Ok(data) => {
            if thread_guilds().any_active() {
                let places: Vec<(Id, Option<Id>)> =
                    data.iter().map(|message| (message.channel_id, message.guild_id.cloned())).collect();
                load_threads_for_messages(&places).await;
            }
            rx::batch(|| {
                crate::message_references().handle_messages_fetch_success(&data);
                mention_feed().handle_recent_mentions_fetch_success(request_id, &data);
            });
            LOGGER.debug(format!("Successfully loaded {} mentions", data.len()));
            Ok(data)
        }
        Err(error) => {
            mention_feed().handle_recent_mentions_fetch_error(request_id);
            LOGGER.error(format!("Fetching recent mentions failed: {error:?}"));
            Err(error)
        }
    }
}

pub async fn fetch() -> Result<Vec<wire::Message>, Error> {
    run_mention_fetch(None).await
}

pub async fn load_more() -> Result<Vec<wire::Message>, Error> {
    let Some(last) = mention_feed().recent_mentions().last().map(|message| message.id) else { return Ok(Vec::new()) };
    run_mention_fetch(Some(last)).await
}

pub fn update_filters(filters: MentionFilters) {
    mention_feed().update_filters(filters);
}

/// The newest of each channel.
fn build_mention_ack_entries(mentions: &[Rc<Message>]) -> Vec<BulkAckEntry> {
    let mut latest_by_channel: IndexMap<Id, Id> = IndexMap::new();
    for mention in mentions {
        let latest = latest_by_channel.entry(mention.channel_id).or_insert(mention.id);
        *latest = (*latest).max(mention.id);
    }
    latest_by_channel.into_iter().map(|(channel_id, message_id)| BulkAckEntry { channel_id, message_id }).collect()
}

pub async fn remove(message_id: Id) -> Result<(), Error> {
    mention_feed().handle_message_delete(message_id);
    let removed = http::delete(endpoints::user_mention(message_id)).done().await;
    if let Err(error) = &removed {
        LOGGER.error(format!("Failed to remove message {message_id} from recent mentions: {error:?}"));
    }
    removed
}

pub async fn mark_loaded_as_read() -> Result<(), Error> {
    let mentions = mention_feed().get_accessible_mentions();
    if mentions.is_empty() {
        return Ok(());
    }
    let message_ids: Vec<Id> = mentions.iter().map(|mention| mention.id).collect();
    let ack_entries = build_mention_ack_entries(&mentions);
    mention_feed().handle_messages_delete(&message_ids);
    // Both at once, as `Promise.all`.
    crate::read_state::read_states_shared::in_background(async move { bulk_ack_entries(&ack_entries).await });
    let marked = http::post(endpoints::USER_MENTIONS_READ).json(&serde_json::json!({"message_ids": message_ids})).done().await;
    if let Err(error) = &marked {
        LOGGER.error(format!("Failed to mark recent mentions as read: {error:?}"));
    }
    marked
}
