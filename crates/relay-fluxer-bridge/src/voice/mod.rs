//! Voice, camera and screen share: the pure layer.
//!
//! Design: `docs/fluxer-ui/voice-video-mapping.md`. Relay's sound never enters
//! the WebView. This module translates Fluxer's gateway op 4, call events,
//! call REST routes and the `call.*` / `devices.*` host calls into Relay's own
//! call steps, which stay in Rust behind `controller::CallEngine`.

pub mod calls;
pub mod controller;
pub mod extras;
pub mod frames;
pub mod host;
pub mod rest;
pub mod states;

#[cfg(test)]
mod tests;

use crate::{ids::Kind, world::Scope, Ids};
use relay_protocol::{Bootstrap, PrivateCall};
use serde_json::{json, Value};

/// A push to the page: `{"kind":"event","topic":..,"value":..}`.
#[derive(Clone, Debug, PartialEq)]
pub struct HostEvent {
    pub topic: &'static str,
    pub value: Value,
}

impl HostEvent {
    pub fn call(value: Value) -> Self {
        Self {
            topic: "call",
            value,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({"kind": "event", "topic": self.topic, "value": self.value})
    }
}

/// The live private call on a Relay channel, if any.
pub fn private_call<'a>(bootstrap: &'a Bootstrap, channel_id: &str) -> Option<&'a PrivateCall> {
    bootstrap.social.calls.iter().find(|call| {
        call.channel_id == channel_id && matches!(call.state.as_str(), "ringing" | "accepted")
    })
}

/// The other person in a private call.
pub fn peer<'a>(call: &'a PrivateCall, own_user_id: &str) -> &'a str {
    if call.caller_id == own_user_id {
        &call.recipient_id
    } else {
        &call.caller_id
    }
}

/// How a Relay voice channel appears in Fluxer: a guild channel, or for a
/// private call the direct conversation with the other person (no guild).
pub fn fluxer_channel(
    scope: &Scope,
    ids: &mut dyn Ids,
    bootstrap: &Bootstrap,
    channel_id: &str,
) -> (Option<String>, String) {
    if let Some(call) = private_call(bootstrap, channel_id) {
        let peer = peer(call, scope.own_user_id);
        return (None, dm_channel(scope, ids, peer));
    }
    (Some(scope.guild_id(ids)), scope.channel_id(ids, channel_id))
}

/// The direct conversation with `peer` on this server (key owned by the
/// people/DM area: `<server id>/<peer user id>`).
pub fn dm_channel(scope: &Scope, ids: &mut dyn Ids, peer: &str) -> String {
    ids.snowflake(Kind::DmChannel, &scope.key(peer), scope.now_ms)
}

/// What a channel snowflake from the client means for voice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceTarget {
    /// A community voice room.
    Room {
        server_id: String,
        channel_id: String,
    },
    /// A direct conversation: a private call with `peer`.
    Peer { server_id: String, peer: String },
}

impl VoiceTarget {
    pub fn server_id(&self) -> &str {
        match self {
            VoiceTarget::Room { server_id, .. } | VoiceTarget::Peer { server_id, .. } => server_id,
        }
    }
}

fn split_key(key: &str) -> Option<(String, String)> {
    let (server, id) = key.split_once('/')?;
    (!server.is_empty() && !id.is_empty()).then(|| (server.to_owned(), id.to_owned()))
}

/// Resolve a channel snowflake the client sent (op 4, call routes).
pub fn resolve_channel(ids: &dyn Ids, snowflake: &str) -> Option<VoiceTarget> {
    if let Some((server_id, channel_id)) = ids
        .relay_id(Kind::Channel, snowflake)
        .as_deref()
        .and_then(split_key)
    {
        return Some(VoiceTarget::Room {
            server_id,
            channel_id,
        });
    }
    let (server_id, peer) = ids
        .relay_id(Kind::DmChannel, snowflake)
        .as_deref()
        .and_then(split_key)?;
    Some(VoiceTarget::Peer { server_id, peer })
}
