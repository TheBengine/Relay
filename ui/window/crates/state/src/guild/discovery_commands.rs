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

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DiscoveryPreviewGuild {
    pub id: Id,
    pub name: Str,
    pub icon: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DiscoveryPreviewChannel {
    pub id: Id,
    pub name: Option<Str>,
    #[serde(rename = "type")]
    pub kind: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DiscoveryChannelPreview {
    pub guild: DiscoveryPreviewGuild,
    pub channel: DiscoveryPreviewChannel,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscoverySearchResponse {
    pub guilds: Vec<DiscoveryGuild>,
    pub total: u32,
    /// By category, when the server counts them.
    pub category_counts: Option<HashMap<u32, u32>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DiscoveryCategory {
    pub id: u32,
    pub name: Str,
    #[serde(default)]
    pub listed_in_all: Option<bool>,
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

pub async fn search_guilds(params: DiscoverySearchParams) -> Result<DiscoverySearchResponse, Error> {
    #[derive(Deserialize)]
    struct Count {
        category_type: u32,
        count: u32,
    }
    #[derive(Deserialize)]
    struct Payload {
        guilds: Vec<DiscoveryGuild>,
        total: u32,
        #[serde(default)]
        category_counts: Option<Vec<Count>>,
    }
    let said = |text: Option<Str>| text.filter(|text| !text.is_empty());
    let request = http::get(endpoints::DISCOVERY_GUILDS)
        .query("limit", params.limit)
        .query("offset", params.offset)
        .query_if("query", said(params.query))
        .query_if("category", params.category)
        .query_if("language", said(params.language))
        .query_if("tag", said(params.tag))
        .query_if("sort_by", said(params.sort_by));
    let Payload { guilds, total, category_counts } = request.send().await?;
    let category_counts = category_counts.map(|counts| counts.iter().map(|entry| (entry.category_type, entry.count)).collect());
    Ok(DiscoverySearchResponse { guilds, total, category_counts })
}

pub async fn get_categories() -> Result<Vec<DiscoveryCategory>, Error> {
    http::get(endpoints::DISCOVERY_CATEGORIES).send().await
}

pub async fn get_channel_preview(guild_id: Id, channel_id: Id) -> Result<DiscoveryChannelPreview, Error> {
    http::get(endpoints::discovery_channel_preview(guild_id, channel_id)).send().await
}

pub async fn join_guild(guild_id: Id) -> Result<(), Error> {
    http::post(endpoints::discovery_join(guild_id)).done().await?;
    LOGGER.debug(format!("Joined guild {guild_id} via discovery"));
    Ok(())
}
