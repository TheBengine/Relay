// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/GatewaySocket.ts and GatewaySubscriptionLedger.ts

//! What the window tells the server on the live connection.

use base::Id;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use view::Str;

fn absent<T>(value: &Option<T>) -> bool {
    value.is_none()
}

/// What the window wants to be told about one community. Fields left at `None` stay as the server has them;
/// empty lists end a subscription.
#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct GuildSubscription {
    #[serde(skip_serializing_if = "absent")]
    pub active: Option<bool>,
    #[serde(skip_serializing_if = "absent")]
    pub member_list_channels: Option<BTreeMap<Id, Vec<(u32, u32)>>>,
    #[serde(skip_serializing_if = "absent")]
    pub member_list_ops: Option<u32>,
    #[serde(skip_serializing_if = "absent")]
    pub typing: Option<bool>,
    #[serde(skip_serializing_if = "absent")]
    pub members: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "absent")]
    pub sync: Option<bool>,
    #[serde(skip_serializing_if = "absent")]
    pub sync_nonce: Option<u64>,
    #[serde(skip_serializing_if = "absent")]
    pub threads: Option<bool>,
    #[serde(skip_serializing_if = "absent")]
    pub thread_member_lists: Option<Vec<Id>>,
    /// `Some(None)` says that no channel has the focus.
    #[serde(skip_serializing_if = "absent")]
    pub focused_channel_id: Option<Option<Id>>,
    #[serde(skip_serializing_if = "absent")]
    pub stage_audience: Option<BTreeMap<Id, Vec<(u32, u32)>>>,
    #[serde(skip_serializing_if = "absent")]
    pub stage_watch: Option<Vec<Id>>,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct CustomStatus {
    pub text: Option<Str>,
    /// ISO 8601.
    pub expires_at: Option<Str>,
    pub emoji_id: Option<Id>,
    pub emoji_name: Option<Str>,
    #[serde(skip_serializing_if = "absent")]
    pub emoji_animated: Option<bool>,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct Presence {
    pub status: Str,
    pub afk: bool,
    pub mobile: bool,
    pub custom_status: Option<CustomStatus>,
}

/// Fields left at `None` keep what was last sent; `Some(None)` takes the custom status away.
#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct PresenceUpdate {
    pub status: Str,
    #[serde(skip_serializing_if = "absent")]
    pub afk: Option<bool>,
    #[serde(skip_serializing_if = "absent")]
    pub mobile: Option<bool>,
    #[serde(skip_serializing_if = "absent")]
    pub custom_status: Option<Option<CustomStatus>>,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct VoiceStateUpdate {
    pub guild_id: Option<Id>,
    pub channel_id: Option<Id>,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub self_video: bool,
    pub self_stream: bool,
    #[serde(skip_serializing_if = "absent")]
    pub viewer_stream_keys: Option<Vec<Str>>,
    pub connection_id: Option<Str>,
    #[serde(skip_serializing_if = "absent")]
    pub p2p: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VoiceSignal {
    pub guild_id: Option<Id>,
    pub channel_id: Id,
    pub to: Str,
    pub data: serde_json::Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalSent {
    Sent,
    /// Above 16,000 bytes; the server would refuse it.
    Oversized,
    Unsent,
}

/// `guild_ids` wins when both are given.
#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct MemberRequest {
    #[serde(skip_serializing_if = "absent")]
    pub guild_id: Option<Id>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub guild_ids: Vec<Id>,
    #[serde(skip_serializing_if = "absent")]
    pub query: Option<Str>,
    #[serde(skip_serializing_if = "absent")]
    pub limit: Option<u32>,
    #[serde(skip_serializing_if = "absent")]
    pub user_ids: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "absent")]
    pub presences: Option<bool>,
    #[serde(skip_serializing_if = "absent")]
    pub nonce: Option<Str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ThreadRead {
    pub thread_id: Id,
    pub ack_message_id: Id,
}

/// The same ids once each, in their first order.
pub(super) fn unique(ids: impl IntoIterator<Item = Id>) -> Vec<Id> {
    let mut seen = HashSet::new();
    ids.into_iter().filter(|id| seen.insert(*id)).collect()
}
