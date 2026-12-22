//! Relay voice members as Fluxer voice states (`VoiceStateResponse` in
//! `packages/schema/src/domains/gateway/GatewaySchemas.ts`).
//!
//! Relay sends the whole member list with every bootstrap; Fluxer expects one
//! VOICE_STATE_UPDATE per change. `Tracker` turns the first into the second.

use super::fluxer_channel;
use crate::{world::Scope, Dispatch, Ids};
use relay_protocol::{Bootstrap, ProtectionLevel, VoiceMember};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Fluxer's connection id for a Relay voice session. Participant identities
/// (`user_{user}_{connection}`) and stream keys are built from it.
pub fn connection_id(session_id: u64) -> String {
    format!("relay-{session_id}")
}

/// The Relay voice session behind a Fluxer connection id.
pub fn session_id(connection_id: &str) -> Option<u64> {
    connection_id.strip_prefix("relay-")?.parse().ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    channel_id: String,
    muted: bool,
    deafened: bool,
    sharing: bool,
    camera: bool,
}

impl Snapshot {
    fn of(member: &VoiceMember) -> Self {
        Self {
            channel_id: member.channel_id.clone(),
            muted: member.muted,
            deafened: member.deafened,
            sharing: member.sharing,
            camera: member.camera,
        }
    }
}

/// One Relay voice member as a Fluxer voice state.
pub fn voice_state(
    scope: &Scope,
    ids: &mut dyn Ids,
    bootstrap: &Bootstrap,
    member: &VoiceMember,
) -> Value {
    let (guild, channel) = fluxer_channel(scope, ids, bootstrap, &member.channel_id);
    json!({
        "guild_id": guild,
        "channel_id": channel,
        "user_id": scope.user_id(ids, &member.user.id),
        "connection_id": connection_id(member.session_id),
        "session_id": member.session_id.to_string(),
        "mute": false,
        "deaf": false,
        "self_mute": member.muted,
        "self_deaf": member.deafened,
        "self_video": member.camera,
        "self_stream": member.sharing,
        "suppress": false,
        "is_mobile": false,
        // Calls are end-to-end protected (MLS call epochs), except in an Open
        // community. A paused call is shown by the call view, not by this flag.
        "e2ee_capable": bootstrap.protection.level != ProtectionLevel::Open,
        "p2p": false,
        // Int32 in Fluxer; it only orders updates for one connection.
        "version": (bootstrap.latest_change_sequence % i32::MAX as u64) as i32,
    })
}

/// Voice states for a guild in READY / GUILD_CREATE: only this guild's rooms.
pub fn guild_voice_states(scope: &Scope, ids: &mut dyn Ids, bootstrap: &Bootstrap) -> Vec<Value> {
    bootstrap
        .voice_members
        .iter()
        .map(|member| voice_state(scope, ids, bootstrap, member))
        .filter(|state| !state["guild_id"].is_null())
        .collect()
}

/// Remembers the last member list of one server and reports the changes.
#[derive(Default)]
pub struct Tracker {
    known: BTreeMap<(String, u64), (Snapshot, Value)>,
    primed: bool,
}

impl Tracker {
    /// The first call only remembers (READY already carried the states).
    pub fn update(
        &mut self,
        scope: &Scope,
        ids: &mut dyn Ids,
        bootstrap: &Bootstrap,
    ) -> Vec<Dispatch> {
        let mut seen = BTreeMap::new();
        let mut out = Vec::new();
        for member in &bootstrap.voice_members {
            let key = (member.user.id.clone(), member.session_id);
            let snapshot = Snapshot::of(member);
            let state = voice_state(scope, ids, bootstrap, member);
            let changed = self.known.get(&key).is_none_or(|(old, _)| *old != snapshot);
            if self.primed && changed {
                out.push(Dispatch {
                    event: "VOICE_STATE_UPDATE",
                    data: state.clone(),
                });
            }
            seen.insert(key, (snapshot, state));
        }
        if self.primed {
            for (key, (_, state)) in &self.known {
                if !seen.contains_key(key) {
                    out.push(Dispatch {
                        event: "VOICE_STATE_UPDATE",
                        data: left(state),
                    });
                }
            }
        }
        self.known = seen;
        self.primed = true;
        out
    }

    /// For a new gateway session: READY resends every state.
    pub fn reset(&mut self) {
        self.known.clear();
        self.primed = false;
    }
}

/// The same voice state with no channel: Fluxer's "left the call".
pub fn left(state: &Value) -> Value {
    let mut state = state.clone();
    state["channel_id"] = Value::Null;
    state["self_video"] = Value::Bool(false);
    state["self_stream"] = Value::Bool(false);
    state
}
