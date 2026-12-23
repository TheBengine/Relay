// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/ChannelCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::{LogError, SharedWork};
use crate::{channels, invites, slowmode};
use base::constants::channel_constants::channel_types;
use base::constants::limit_constants::CHANNEL_RATE_LIMIT_PER_USER_MAX;
use base::wire::{self, Overwrite};
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;

const LOGGER: Logger = Logger::new("Channels");
const MAX_CONCURRENT_SLOWMODE_STATE_REQUESTS: usize = 32;
const SLOWMODE_STATE_REQUEST_TIMEOUT_MS: i32 = 15_000;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ChannelRtcRegion {
    pub id: Str,
    pub name: Str,
    pub emoji: Str,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct ChannelFollowerStatsResponse {
    pub channel_count: u32,
    pub guild_count: u32,
}

/// Loose numbers, because a server that answers nonsense is not obeyed.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ChannelSlowmodeStateResponse {
    pub rate_limit_per_user: f64,
    pub retry_after_ms: f64,
    #[serde(default)]
    pub can_bypass: Option<bool>,
}

async fn request_channel_patch(channel_id: Id, body: &(impl Serialize + ?Sized)) -> Result<wire::Channel, Error> {
    http::patch(endpoints::channel(channel_id)).json(body).send().await
}

fn is_private_channel(channel_id: Id) -> bool {
    channels().get_channel(channel_id).is_some_and(|channel| {
        channel.guild_id.is_none() && matches!(channel.kind, channel_types::DM | channel_types::GROUP_DM)
    })
}

fn is_whole(value: f64, most: f64) -> bool {
    value.fract() == 0.0 && (0.0..=most).contains(&value)
}

fn sync_slowmode_timestamp(channel_id: Id, data: &ChannelSlowmodeStateResponse) {
    let most = f64::from(CHANNEL_RATE_LIMIT_PER_USER_MAX);
    let Some(can_bypass) = data.can_bypass else {
        LOGGER.warn(format!("Ignoring invalid slowmode bypass state for channel {channel_id}"));
        return;
    };
    if !is_whole(data.rate_limit_per_user, most) {
        LOGGER.warn(format!("Ignoring invalid slowmode rate limit for channel {channel_id}"));
        return;
    }
    if data.rate_limit_per_user <= 0.0 || can_bypass {
        slowmode().clear_channel(channel_id);
        return;
    }
    if !is_whole(data.retry_after_ms, most * 1000.0) {
        LOGGER.warn(format!("Ignoring invalid slowmode retry window for channel {channel_id}"));
        return;
    }
    if data.retry_after_ms <= 0.0 {
        slowmode().clear_channel(channel_id);
    } else {
        slowmode().update_slowmode_remaining(channel_id, data.retry_after_ms);
    }
}

/// `params`: `name`, `url`, `type`, `parent_id`, `bitrate`, `user_limit`, `voice_connection_limit`, `permission_overwrites`.
pub async fn create(guild_id: Id, params: &(impl Serialize + ?Sized)) -> Result<wire::Channel, Error> {
    http::post(endpoints::guild_channels(guild_id)).json(params).send().await.or_log(LOGGER, "Failed to create channel")
}

/// `params`: what changes, as the server names it.
pub async fn update(channel_id: Id, params: &(impl Serialize + ?Sized)) -> Result<wire::Channel, Error> {
    request_channel_patch(channel_id, params).await.or_log(LOGGER, format!("Failed to update channel {channel_id}"))
}

pub async fn fetch_follower_stats(channel_id: Id) -> Result<ChannelFollowerStatsResponse, Error> {
    http::get(endpoints::channel_follower_stats(channel_id)).send().await
}

pub async fn update_group_dm_nickname(channel_id: Id, user_id: Id, nickname: Option<&str>) -> Result<wire::Channel, Error> {
    let nicks = HashMap::from([(user_id, nickname)]);
    let what = format!("Failed to update nickname for user {user_id} in channel {channel_id}");
    request_channel_patch(channel_id, &json!({ "nicks": nicks })).await.or_log(LOGGER, what)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RemoveChannelOptions {
    /// `None`: when it is a private one.
    pub optimistic: Option<bool>,
    pub delete_messages: bool,
}

pub async fn remove(channel_id: Id, silent: bool, options: RemoveChannelOptions) -> Result<(), Error> {
    let optimistic = options.optimistic.unwrap_or_else(|| is_private_channel(channel_id));
    if optimistic {
        channels().remove_channel_optimistically(channel_id);
    }
    let result = http::delete(endpoints::channel(channel_id))
        .query_if("silent", silent.then_some(true))
        .query_if("delete_messages", options.delete_messages.then_some(true))
        .done()
        .await;
    if optimistic {
        match result {
            Ok(()) => channels().clear_optimistically_removed_channel(channel_id),
            Err(_) => channels().rollback_channel_deletion(channel_id),
        }
    }
    result.or_log(LOGGER, format!("Failed to delete channel {channel_id}"))
}

pub async fn bulk_delete_my_messages(channel_id: Id) -> Result<(), Error> {
    let request = http::post(endpoints::channel_bulk_delete_my_messages(channel_id)).json(&json!({}));
    request.done().await.or_log(LOGGER, format!("Failed to delete caller's messages in channel {channel_id}"))?;
    LOGGER.debug(format!("Deleted caller's messages in channel {channel_id}"));
    Ok(())
}

pub async fn update_permission_overwrites(channel_id: Id, permission_overwrites: &[Overwrite]) -> Result<wire::Channel, Error> {
    let what = format!("Failed to update permission overwrites for channel {channel_id}");
    request_channel_patch(channel_id, &json!({ "permission_overwrites": permission_overwrites })).await.or_log(LOGGER, what)
}

pub async fn fetch_channel_invites(channel_id: Id) -> Result<Vec<wire::Invite>, Error> {
    invites().handle_channel_invites_fetch_pending(channel_id);
    let answer = http::get(endpoints::channel_invites(channel_id)).send::<Option<Vec<wire::Invite>>>().await;
    match answer.or_log(LOGGER, format!("Failed to fetch invites for channel {channel_id}")) {
        Ok(data) => {
            let data = data.unwrap_or_default();
            invites().handle_channel_invites_fetch_success(channel_id, &data);
            Ok(data)
        }
        Err(error) => {
            invites().handle_channel_invites_fetch_error(channel_id);
            Err(error)
        }
    }
}

type SlowmodeFetch = SharedWork<Option<ChannelSlowmodeStateResponse>>;
thread_local! {
    static IN_FLIGHT_SLOWMODE_FETCHES: RefCell<HashMap<Id, SlowmodeFetch>> = RefCell::default();
}

async fn request_slowmode_state(channel_id: Id) -> Option<ChannelSlowmodeStateResponse> {
    let request = http::get(endpoints::channel_slowmode(channel_id)).timeout(SLOWMODE_STATE_REQUEST_TIMEOUT_MS as u32);
    let answer = request.send::<Option<ChannelSlowmodeStateResponse>>().await;
    let data = answer.or_log(LOGGER, format!("Failed to fetch slowmode state for channel {channel_id}")).ok().flatten();
    if let Some(data) = &data {
        sync_slowmode_timestamp(channel_id, data);
    }
    IN_FLIGHT_SLOWMODE_FETCHES.with_borrow_mut(|fetches| fetches.remove(&channel_id));
    data
}

/// Asks once, however many want to know at the same time.
pub async fn fetch_slowmode_state(channel_id: Id) -> Option<ChannelSlowmodeStateResponse> {
    let (existing, count) = IN_FLIGHT_SLOWMODE_FETCHES.with_borrow(|fetches| (fetches.get(&channel_id).cloned(), fetches.len()));
    if let Some(existing) = existing {
        return existing.wait().await;
    }
    if count >= MAX_CONCURRENT_SLOWMODE_STATE_REQUESTS {
        LOGGER.warn(format!("Skipping slowmode state fetch for channel {channel_id}; request capacity is full"));
        return None;
    }
    let fetch = SharedWork::start(request_slowmode_state(channel_id));
    IN_FLIGHT_SLOWMODE_FETCHES.with_borrow_mut(|fetches| fetches.insert(channel_id, fetch.clone()));
    fetch.wait().await
}

pub async fn fetch_rtc_regions(channel_id: Id) -> Result<Vec<ChannelRtcRegion>, Error> {
    let answer = http::get(endpoints::channel_rtc_regions(channel_id)).send::<Option<Vec<ChannelRtcRegion>>>().await;
    let answer = answer.or_log(LOGGER, format!("Failed to fetch RTC regions for channel {channel_id}"))?;
    Ok(answer.unwrap_or_default())
}
