// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/discovery/commands/DiscoveryCommands.ts

use crate::app::endpoints;
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Deserialize;
use std::collections::HashMap;

const LOGGER: Logger = Logger::new("Discovery");

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DiscoveryGuild {
    pub id: Id,
    pub name: Str,
    pub icon: Option<Str>,
    pub banner: Option<Str>,
    pub description: Option<Str>,
    pub category_type: u32,
    pub primary_language: Option<Str>,
    pub custom_tags: Vec<Str>,
    pub member_count: u32,
    pub online_count: u32,
    pub features: Vec<Str>,
    pub badge_ids: Vec<Str>,
    pub verification_level: u32,
    pub visits_enabled: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscoverySearchResponse {
    pub guilds: Vec<DiscoveryGuild>,
    pub total: u32,
    /// By category, when the server counts them.
    pub category_counts: Option<HashMap<u32, u32>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscoverySearchParams {
    pub query: Option<Str>,
    pub category: Option<u32>,
    pub language: Option<Str>,
    pub tag: Option<Str>,
    pub sort_by: Option<Str>,
    pub limit: u32,
    pub offset: u32,
}

pub async fn join_guild(guild_id: Id) -> Result<(), Error> {
    http::post(endpoints::discovery_join(guild_id)).done().await?;
    LOGGER.debug(format!("Joined guild {guild_id} via discovery"));
    Ok(())
}
