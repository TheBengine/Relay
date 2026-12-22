//! Relay private calls (`Bootstrap.social.calls`) as Fluxer CALL_CREATE,
//! CALL_UPDATE and CALL_DELETE (`features/voice/events/Call*.ts`). Fluxer
//! names a call by its direct conversation; Relay by the call's room.

use super::{dm_channel, peer, states};
use crate::{world::Scope, Dispatch, Ids};
use relay_protocol::{Bootstrap, PrivateCall};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A call Fluxer should still show. "declined", "cancelled", "ended" and
/// "missed" calls are gone, and so is one past its expiry.
pub fn live(call: &PrivateCall, now_unix: u64) -> bool {
    matches!(call.state.as_str(), "ringing" | "accepted") && call.expires_at > now_unix
}

fn payload(
    scope: &Scope,
    ids: &mut dyn Ids,
    bootstrap: &Bootstrap,
    call: &PrivateCall,
    own: Option<&states::OwnSeat>,
) -> Value {
    let channel = dm_channel(scope, ids, peer(call, scope.own_user_id));
    let ringing: Vec<String> = if call.state == "ringing" {
        vec![scope.user_id(ids, &call.recipient_id)]
    } else {
        Vec::new()
    };
    let voice_states: Vec<Value> = bootstrap
        .voice_members
        .iter()
        .filter(|member| member.channel_id == call.channel_id)
        .map(|member| {
            let member = states::shown(scope, bootstrap, member, own);
            states::voice_state(scope, ids, bootstrap, &member)
        })
        .collect();
    json!({
        "channel_id": channel,
        "ringing": ringing,
        "voice_states": voice_states,
    })
}

/// The clock for expiry: the server's own time sample when it sent one.
pub fn server_now(bootstrap: &Bootstrap, fallback_unix: u64) -> u64 {
    match bootstrap.social.server_time {
        0 => fallback_unix,
        time => time,
    }
}

/// Remembers one server's live calls and reports the changes.
#[derive(Default)]
pub struct Tracker {
    known: BTreeMap<String, (String, Value)>,
}

impl Tracker {
    pub fn update(
        &mut self,
        scope: &Scope,
        ids: &mut dyn Ids,
        bootstrap: &Bootstrap,
        now_unix: u64,
        own: Option<&states::OwnSeat>,
    ) -> Vec<Dispatch> {
        let mut out = Vec::new();
        let mut seen = BTreeMap::new();
        for call in bootstrap
            .social
            .calls
            .iter()
            .filter(|call| live(call, now_unix))
        {
            let data = payload(scope, ids, bootstrap, call, own);
            match self.known.get(&call.id) {
                None => out.push(Dispatch {
                    event: "CALL_CREATE",
                    data: data.clone(),
                }),
                Some((state, _)) if *state != call.state => out.push(Dispatch {
                    event: "CALL_UPDATE",
                    data: data.clone(),
                }),
                Some(_) => {}
            }
            seen.insert(call.id.clone(), (call.state.clone(), data));
        }
        for (id, (_, data)) in &self.known {
            if !seen.contains_key(id) {
                out.push(Dispatch {
                    event: "CALL_DELETE",
                    data: json!({"channel_id": data["channel_id"]}),
                });
            }
        }
        self.known = seen;
        out
    }

    pub fn reset(&mut self) {
        self.known.clear();
    }
}

/// The live call with `peer`, newest first.
pub fn call_with<'a>(
    bootstrap: &'a Bootstrap,
    own_user_id: &str,
    peer_id: &str,
    now_unix: u64,
) -> Option<&'a PrivateCall> {
    bootstrap
        .social
        .calls
        .iter()
        .filter(|call| live(call, now_unix) && peer(call, own_user_id) == peer_id)
        .max_by_key(|call| call.expires_at)
}
