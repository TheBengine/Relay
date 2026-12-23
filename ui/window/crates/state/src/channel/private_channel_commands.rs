// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/PrivateChannelCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use crate::navigation::navigation::NavigationMode;
use crate::navigation::navigation_commands;
use crate::{channels, user_pinned_dm};
use base::{wire, Id};
use host::http::{self, Error};
use host::log::Logger;
use serde_json::json;

const LOGGER: Logger = Logger::new("PrivateChannelCommands");

async fn request_user_channel(body: serde_json::Value) -> Result<wire::Channel, Error> {
    http::post(endpoints::USER_CHANNELS).json(&body).send().await
}

fn find_existing_dm(user_id: Id) -> Option<wire::Channel> {
    let channels = channels().dm_channels();
    let found = channels.iter().find(|channel| channel.is_dm() && channel.recipient_ids.contains(&user_id));
    found.map(|channel| channel.to_wire())
}

pub async fn create(user_id: Id) -> Result<wire::Channel, Error> {
    request_user_channel(json!({ "recipient_id": user_id })).await.or_log(LOGGER, "Failed to create private channel")
}

pub async fn create_group_dm(recipient_ids: &[Id]) -> Result<wire::Channel, Error> {
    request_user_channel(json!({ "recipients": recipient_ids })).await.or_log(LOGGER, "Failed to create group DM")
}

pub async fn remove_recipient(channel_id: Id, user_id: Id) -> Result<(), Error> {
    let request = http::delete(endpoints::channel_recipient(channel_id, user_id));
    request.done().await.or_log(LOGGER, "Failed to remove recipient")
}

pub async fn ensure_dm_channel(user_id: Id) -> Result<Id, Error> {
    Ok(ensure_dm_channel_response(user_id).await?.id)
}

pub async fn ensure_dm_channel_response(user_id: Id) -> Result<wire::Channel, Error> {
    if let Some(existing) = find_existing_dm(user_id) {
        return Ok(existing);
    }
    let created = create(user_id).await.or_log(LOGGER, "Failed to ensure DM channel")?;
    channels().handle_channel_create(&created);
    Ok(created)
}

pub async fn open_dm_channel(user_id: Id) -> Result<(), Error> {
    let channel = ensure_dm_channel_response(user_id).await.or_log(LOGGER, "Failed to open DM channel")?;
    navigation_commands::select_channel(Some(Id::ME), Some(channel.id), None, NavigationMode::Push);
    Ok(())
}

pub async fn pin_dm_channel(channel_id: Id) -> Result<(), Error> {
    let request = http::put(endpoints::user_channel_pin(channel_id));
    request.done().await.or_log(LOGGER, "Failed to pin DM channel")?;
    user_pinned_dm().pin_dm(channel_id);
    Ok(())
}

pub async fn unpin_dm_channel(channel_id: Id) -> Result<(), Error> {
    let request = http::delete(endpoints::user_channel_pin(channel_id));
    request.done().await.or_log(LOGGER, "Failed to unpin DM channel")?;
    user_pinned_dm().unpin_dm(channel_id);
    Ok(())
}

pub async fn add_recipient(channel_id: Id, user_id: Id) -> Result<(), Error> {
    let request = http::put(endpoints::channel_recipient(channel_id, user_id));
    request.done().await.or_log(LOGGER, "Failed to add recipient")
}
