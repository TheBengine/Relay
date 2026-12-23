// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/ChannelFollowCommands.ts

use super::shared_work::LogError;
use crate::app::endpoints;
use base::Id;
use host::http::{self, Error};
use host::log::Logger;
use serde::Deserialize;
use serde_json::json;

const LOGGER: Logger = Logger::new("ChannelFollowCommands");

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct FollowedChannelResponse {
    pub channel_id: Id,
    pub webhook_id: Id,
}

pub async fn follow_channel(source_channel_id: Id, target_channel_id: Id) -> Result<FollowedChannelResponse, Error> {
    let body = json!({ "webhook_channel_id": target_channel_id });
    let request = http::post(endpoints::channel_followers(source_channel_id)).json(&body);
    request.send().await.or_log(LOGGER, format!("Failed to follow channel {source_channel_id} into {target_channel_id}"))
}
