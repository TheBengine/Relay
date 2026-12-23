// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/webhook/commands/WebhookCommands.ts

use super::webhooks::Webhook;
use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use crate::webhooks;
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Serialize;
use serde_json::json;

const LOGGER: Logger = Logger::new("WebhookCommands");

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateWebhookParams {
    pub webhook_id: Id,
    pub name: Option<Str>,
    /// `None` takes it away.
    pub avatar: Option<Str>,
}

#[derive(Serialize)]
struct WebhookPatchRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<Str>,
    avatar: Option<Str>,
}

pub async fn fetch_guild_webhooks(guild_id: Id) -> Result<Vec<Webhook>, Error> {
    webhooks().handle_guild_webhooks_fetch_pending(guild_id);
    let answer = http::get(endpoints::guild_webhooks(guild_id)).send::<Vec<Webhook>>().await;
    match &answer {
        Ok(data) => webhooks().handle_guild_webhooks_fetch_success(guild_id, data),
        Err(_) => webhooks().handle_guild_webhooks_fetch_error(guild_id),
    }
    answer.or_log(LOGGER, format!("Failed to fetch webhooks for guild {guild_id}"))
}

pub async fn fetch_channel_webhooks(guild_id: Id, channel_id: Id) -> Result<Vec<Webhook>, Error> {
    webhooks().handle_channel_webhooks_fetch_pending(channel_id);
    let answer = http::get(endpoints::channel_webhooks(channel_id)).send::<Vec<Webhook>>().await;
    match &answer {
        Ok(data) => webhooks().handle_channel_webhooks_fetch_success(channel_id, guild_id, data),
        Err(_) => webhooks().handle_channel_webhooks_fetch_error(channel_id),
    }
    answer.or_log(LOGGER, format!("Failed to fetch webhooks for channel {channel_id}"))
}

pub async fn create_webhook(channel_id: Id, name: Str, avatar: Option<Str>) -> Result<Webhook, Error> {
    let request = http::post(endpoints::channel_webhooks(channel_id)).json(&WebhookPatchRequest { name: Some(name), avatar });
    let data: Webhook = request.send().await.or_log(LOGGER, format!("Failed to create webhook for channel {channel_id}"))?;
    webhooks().handle_webhook_create(&data);
    Ok(data)
}

pub async fn delete_webhook(webhook_id: Id) -> Result<(), Error> {
    let existing = rx::untracked(|| webhooks().get_webhook(webhook_id));
    let deleted = http::delete(endpoints::webhook(webhook_id)).done().await;
    deleted.or_log(LOGGER, format!("Failed to delete webhook {webhook_id}"))?;
    let place = existing.map(|webhook| (webhook.channel_id, webhook.guild_id)).unzip();
    webhooks().handle_webhook_delete(webhook_id, place.0, place.1);
    Ok(())
}

pub async fn move_webhook(webhook_id: Id, new_channel_id: Id) -> Result<Webhook, Error> {
    let Some(existing) = rx::untracked(|| webhooks().get_webhook(webhook_id)) else {
        LOGGER.error(format!("Webhook {webhook_id} not found"));
        return Err(Error::default());
    };
    let request = http::patch(endpoints::webhook(webhook_id)).json(&json!({ "channel_id": new_channel_id }));
    let moved = request.send::<Webhook>().await;
    let data = moved.or_log(LOGGER, format!("Failed to move webhook {webhook_id} to channel {new_channel_id}"))?;
    rx::batch(|| {
        webhooks().handle_webhooks_update(existing.guild_id, existing.channel_id);
        webhooks().handle_webhook_create(&data);
    });
    Ok(data)
}

/// One after the other; answers those that worked.
pub async fn update_webhooks(updates: Vec<UpdateWebhookParams>) -> Vec<Webhook> {
    let mut results = Vec::new();
    for UpdateWebhookParams { webhook_id, name, avatar } in updates {
        let request = http::patch(endpoints::webhook(webhook_id)).json(&WebhookPatchRequest { name, avatar });
        if let Ok(data) = request.send::<Webhook>().await.or_log(LOGGER, format!("Failed to update webhook {webhook_id}")) {
            webhooks().handle_webhook_create(&data);
            results.push(data);
        }
    }
    results
}
