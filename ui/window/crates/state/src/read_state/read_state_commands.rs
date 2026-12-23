// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/commands/ReadStateCommands.ts

use crate::read_state::read_states_shared::{chunk_entries, get_messages};
use crate::{channels, read_states};
use base::Id;
use host::http::Error;
use host::log::Logger;

const LOGGER: Logger = Logger::new("ReadStateCommands");
const BULK_ACK_BATCH_SIZE: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BulkAckEntry {
    pub channel_id: Id,
    pub message_id: Id,
}

fn previous_readable_message_id(channel_id: Id, message_id: Id) -> Option<Id> {
    let messages = get_messages(channel_id).list;
    let Some(index) = messages.iter().position(|message| message.id == message_id) else {
        LOGGER.debug("Message not found in cache; skipping mark-as-unread request");
        return None;
    };
    let previous = index.checked_sub(1).and_then(|index| messages.get(index));
    Some(previous.map_or_else(|| message_id.previous_millisecond(), |message| message.id))
}

fn latest_bulk_ack_entry(channel_id: Id) -> Option<BulkAckEntry> {
    let newest = read_states().last_message_id(channel_id);
    let message_id = newest.or_else(|| channels().get_channel(channel_id)?.last_message_id)?;
    Some(BulkAckEntry { channel_id, message_id })
}

pub fn ack(channel_id: Id, immediate: bool, force: bool) {
    LOGGER.debug(format!("Acking channel {channel_id}, immediate={immediate}, force={force}"));
    read_states().handle_channel_ack(channel_id, None, immediate, force);
}

pub fn ack_with_sticky_unread(channel_id: Id) {
    LOGGER.debug(format!("Acking channel {channel_id} with sticky unread preservation"));
    read_states().handle_channel_ack_with_sticky_unread(channel_id);
}

async fn manual_ack(channel_id: Id, message_id: Id) -> Result<(), Error> {
    let mention_count = read_states().get_manual_ack_mention_count(channel_id, message_id);
    let sent = read_states().send_manual_ack(channel_id, message_id, mention_count).await;
    if let Err(error) = &sent {
        LOGGER.error(format!("Failed to manual ack {message_id}: {error:?}"));
    }
    sent
}

pub async fn mark_as_unread(channel_id: Id, message_id: Id) -> Result<(), Error> {
    let Some(ack_message_id) = previous_readable_message_id(channel_id, message_id).filter(|id| *id != Id(0)) else {
        LOGGER.debug("Unable to determine a previous message to ack; skipping mark-as-unread request");
        return Ok(());
    };
    LOGGER.debug(format!("Acking {ack_message_id} to mark {message_id} as unread"));
    manual_ack(channel_id, ack_message_id).await
}

pub fn clear_manual_ack(channel_id: Id) {
    read_states().handle_clear_manual_ack(channel_id);
}

pub fn clear_sticky_unread(channel_id: Id) {
    LOGGER.debug(format!("Clearing sticky unread for {channel_id}"));
    read_states().clear_sticky_unread(channel_id);
}

pub async fn bulk_ack_channels(channel_ids: &[Id]) {
    let entries: Vec<BulkAckEntry> = channel_ids.iter().filter_map(|id| latest_bulk_ack_entry(*id)).collect();
    bulk_ack_entries(&entries).await;
}

pub async fn bulk_ack_entries(entries: &[BulkAckEntry]) {
    for chunk in chunk_entries(entries, BULK_ACK_BATCH_SIZE) {
        let chunk: Vec<(Id, Id)> = chunk.iter().map(|entry| (entry.channel_id, entry.message_id)).collect();
        rx::batch(|| read_states().handle_bulk_channel_ack(&chunk));
        read_states().flush_pending_acks().await;
    }
}
