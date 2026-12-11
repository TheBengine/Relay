//! The foundation's stand-in routes: enough for the page to sign in and read
//! a channel before the area modules are wired. They are asked last, so an
//! area that claims one of these paths replaces it.

use super::{Area, Core, Outcome};
use crate::network::{Command, Target, Update};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::world::{self, Scope};
use relay_fluxer_bridge::{Ids, Request, Response};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;

pub(super) const AREA: Area = Area {
    name: "foundation",
    rest,
    on_update,
    ..Area::NONE
};

thread_local! {
    /// History requests on their way: request id to ticket and server id.
    /// The bridge runs on one thread, so the map lives with it.
    static HISTORY: RefCell<HashMap<u64, (Ticket, String)>> = RefCell::new(HashMap::new());
}

fn rest(core: &mut Core, request: &Request) -> Option<Outcome> {
    match (request.method.as_str(), request.segments().as_slice()) {
        // The Relay session is already open in Relay's core on this PC; the
        // page only gets its own token for this run. The people area replaces
        // this with the real sign-in.
        ("POST", ["auth", "login"]) => Some(Outcome::Now(match own_user(core) {
            Some(user) => Response::ok(json!({
                "token": core.page_token(), "user_id": user["id"], "user": user
            })),
            None => Response::error(
                401,
                "RELAY_NOT_SIGNED_IN",
                "Relay is not signed in to a server yet.",
            ),
        })),
        ("GET", ["users", "@me"]) => Some(Outcome::Now(match own_user(core) {
            Some(user) => Response::ok(user),
            None => Response::error(401, "UNAUTHORIZED", "Not signed in."),
        })),
        ("GET", ["channels", channel, "messages"]) => Some(history(core, request, channel)),
        _ => None,
    }
}

fn own_user(core: &mut Core) -> Option<Value> {
    let now = core.now_ms();
    core.engine().own_user(now)
}

fn history(core: &mut Core, request: &Request, channel: &str) -> Outcome {
    // Only the newest page; paging belongs to the messaging area.
    if ["before", "after", "around"]
        .iter()
        .any(|key| request.query_value(key).is_some())
    {
        return Outcome::Now(Response::ok(json!([])));
    }
    let Some(key) = Ids::relay_id(&*core.ids(), Kind::Channel, channel) else {
        return Outcome::Now(Response::error(404, "UNKNOWN_CHANNEL", "Unknown channel."));
    };
    let Some((server_id, channel_id)) = key.split_once('/') else {
        return Outcome::Now(Response::error(404, "UNKNOWN_CHANNEL", "Unknown channel."));
    };
    let request_id = core.request_id();
    let command = Command::History {
        target: Target::Channel(channel_id.to_owned()),
        before: None,
        request_id,
    };
    if let Err(response) = core.on_server(server_id, command) {
        return Outcome::Now(response);
    }
    let ticket = core.defer();
    HISTORY.with(|map| {
        map.borrow_mut()
            .insert(request_id, (ticket, server_id.to_owned()))
    });
    Outcome::Later(ticket)
}

fn on_update(core: &mut Core, update: &Update) {
    match update {
        Update::History {
            page, request_id, ..
        } => {
            let Some((ticket, server_id)) = HISTORY.with(|map| map.borrow_mut().remove(request_id))
            else {
                return;
            };
            let Some(own_user_id) = core.server(&server_id).map(|server| server.user.id.clone())
            else {
                return core.complete(ticket, Response::ok(json!([])));
            };
            let scope = Scope {
                server_id: &server_id,
                own_user_id: &own_user_id,
                now_ms: core.now_ms(),
            };
            let mut messages: Vec<Value> = page
                .messages
                .iter()
                .filter_map(|message| world::message(&scope, core.ids(), message, &message.content))
                .collect();
            // The client wants the newest message first.
            messages.reverse();
            core.complete(ticket, Response::ok(Value::Array(messages)));
        }
        Update::RequestFailed { request_id, error } => {
            if let Some((ticket, _)) = HISTORY.with(|map| map.borrow_mut().remove(request_id)) {
                core.complete(ticket, Response::error(502, "RELAY_FAILED", error));
            }
        }
        _ => {}
    }
}
