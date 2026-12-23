// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/CrosspostSourceCommands.ts

use super::shared_work::LogError;
use crate::app::endpoints;
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Deserialize;

const LOGGER: Logger = Logger::new("CrosspostSourceCommands");

/// The community from which a message was published.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CrosspostSourceGuild {
    pub id: Id,
    pub name: Str,
    pub icon: Option<Str>,
    pub banner: Option<Str>,
    pub description: Option<Str>,
    pub features: Vec<Str>,
    pub badge_ids: Vec<Str>,
    pub approximate_member_count: Option<u32>,
    pub approximate_presence_count: Option<u32>,
    pub discoverable: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct CrosspostSourceResponse {
    pub guild: CrosspostSourceGuild,
}

pub async fn fetch_crosspost_source(channel_id: Id, message_id: Id) -> Result<CrosspostSourceResponse, Error> {
    let answer = http::get(endpoints::channel_message_crosspost_source(channel_id, message_id)).send().await;
    answer.or_log(LOGGER, format!("Failed to fetch crosspost source for message {message_id} in {channel_id}"))
}
