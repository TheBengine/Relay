//! Call REST routes (`features/app/constants/Endpoints.ts`, used by
//! `features/voice/commands/CallCommands.ts` and `StageCommands.ts`).
//!
//! These paths sit under `/channels`, which `messaging` owns, so `voice` must
//! come before `messaging` in the wiring's `AREAS` list.

use super::{resolve_channel, VoiceTarget};
use crate::{Ids, Request, Response};
use relay_protocol::Bootstrap;
use serde_json::json;

#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    Now(Response),
    /// `GET /channels/{dm}/call`: answer `ringable(..)` for that server.
    Eligibility {
        server_id: String,
        peer: String,
    },
    /// `POST /channels/{dm}/call/ring`.
    Ring {
        server_id: String,
        peer: String,
    },
    /// `POST /channels/{dm}/call/stop-ringing`.
    StopRinging {
        server_id: String,
        peer: String,
    },
}

/// Whether a private call can be placed: the server supports it, and the
/// other person is a friend and not blocked (egui `start_friend_call`).
pub fn ringable(bootstrap: &Bootstrap, peer: &str) -> bool {
    bootstrap
        .capabilities
        .iter()
        .any(|cap| cap == "private-calls-v1")
        && bootstrap.social.friends.iter().any(|id| id == peer)
        && !bootstrap.social.blocked.iter().any(|id| id == peer)
}

pub fn eligibility(ringable: bool) -> Response {
    Response::ok(json!({ "ringable": ringable }))
}

pub fn route(request: &Request, ids: &dyn Ids) -> Option<Plan> {
    let segments = request.segments();
    let method = request.method.as_str();
    match segments.as_slice() {
        ["channels", channel, "call", rest @ ..] => {
            let target = resolve_channel(ids, channel);
            let peer = match &target {
                Some(VoiceTarget::Peer { server_id, peer }) => {
                    Some((server_id.clone(), peer.clone()))
                }
                _ => None,
            };
            Some(match (method, rest, peer) {
                ("GET", [], Some((server_id, peer))) => Plan::Eligibility { server_id, peer },
                ("GET", [], None) => Plan::Now(eligibility(false)),
                // Region choice: Relay has no regions.
                ("PATCH", [], _) => Plan::Now(Response::no_content()),
                ("POST", ["ring"], Some((server_id, peer))) => Plan::Ring { server_id, peer },
                ("POST", ["stop-ringing"], Some((server_id, peer))) => {
                    Plan::StopRinging { server_id, peer }
                }
                ("POST", ["ring" | "stop-ringing"], None) => Plan::Now(Response::error(
                    400,
                    "CANNOT_RING",
                    "Only direct conversations can ring.",
                )),
                _ => Plan::Now(Response::unsupported("this call action")),
            })
        }
        ["channels", _, "rtc-regions"] if method == "GET" => {
            Some(Plan::Now(Response::ok(json!([]))))
        }
        // No picture of a screen share leaves the call: previews come from
        // the decoded frames in the page, never from an upload.
        ["streams", ..] => Some(Plan::Now(Response::unsupported("stream previews"))),
        ["guilds", _, "voice-states", ..] => {
            Some(Plan::Now(Response::unsupported("stage channels yet")))
        }
        _ => None,
    }
}
