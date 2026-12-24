//! Messaging: sending, reading and changing messages through Relay's core.
//!
//! The map of every Fluxer call to Relay's commands is
//! `docs/fluxer-ui/messaging-map.md`. This module is the pure half: Relay
//! types and Fluxer JSON in, Fluxer JSON, gateway events and plans out. The
//! half that sends `network::Command`s lives in
//! `crates/relay-client/src/fluxer_bridge/messaging.rs`.
pub mod clips;
pub mod embeds;
pub mod events;
pub mod expressions;
pub mod forwards;
pub mod inbox;
pub mod local;
pub mod media;
pub mod mentions;
pub mod message;
pub mod multipart;
pub mod polls;
pub mod readstate;
pub mod routes;
pub mod threads;
pub mod voice;
pub mod waits;

use crate::{Ids, Request, Response};

/// Every messaging route: `None` when the request belongs to another area.
pub fn route(
    request: &Request,
    ids: &mut dyn Ids,
    directory: &dyn routes::Directory,
) -> Option<routes::Plan> {
    if request.method == "GET" && request.segments().as_slice() == ["experiments"] {
        return Some(routes::Plan::Now(Response::ok(polls::rollout())));
    }
    if let Some(plan) = inbox::route(request, ids, directory) {
        return Some(plan);
    }
    routes::route(request, ids, directory)
}
