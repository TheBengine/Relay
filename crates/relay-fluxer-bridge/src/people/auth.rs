//! Sign-in, sign-up, sign-out and sessions.
//!
//! Fluxer signs in to one instance with a username or email. Relay signs in
//! per server. Fluxer's username-instance form accepts `name@host`, so the
//! bridge reads the host as the Relay server's address; a bare name means
//! the community the person used last (the wiring knows it). The Relay
//! account (Friends service) signs in through Relay's own start page, not
//! this form.
//!
//! The token the client stores is only an opaque handle the wiring hands
//! out. Relay's session secrets, passwords and remembered logins stay in Rust
//! and the Windows vault; they are never put in a [`Response`].

use super::routes::{Method, Plan, RelayCall, Then};
use super::View;
use crate::{Request, Response};
use serde_json::{json, Value};

/// Relay's answer when a second factor is needed
/// (`relay_protocol::AUTHENTICATOR_REQUIRED`).
pub use relay_protocol::{AUTHENTICATOR_INVALID, AUTHENTICATOR_REQUIRED};

/// `name@host` from the sign-in field: the Relay username and, when given,
/// the server's address.
/// The password the Relay-only start page sends after Relay's core has
/// signed in itself (Relay account, saved session): "use the session the
/// core already holds". It starts with a control character, so nobody can
/// type it, and it never reaches a server.
pub const RELAY_SESSION: &str = "\u{1}relay-session";

/// Answer to `RELAY_SESSION` when the core holds no matching session.
pub fn no_open_session() -> Response {
    Response::error(
        401,
        "RELAY_SESSION_MISSING",
        "Relay is not signed in to this account any more. Sign in again.",
    )
}

pub fn parse_login(login: &str) -> Option<(String, Option<String>)> {
    let login = login.trim();
    let (name, host) = match login.rsplit_once('@') {
        Some((name, host)) if !name.is_empty() && !host.is_empty() => (name, Some(host)),
        Some(_) => return None,
        None => (login, None),
    };
    if name.is_empty() || name.chars().any(char::is_whitespace) {
        return None;
    }
    let host = host.map(|host| {
        if host.starts_with("http://") || host.starts_with("https://") {
            host.trim_end_matches('/').to_owned()
        } else {
            format!("https://{}", host.trim_end_matches('/'))
        }
    });
    Some((name.to_owned(), host))
}

/// The answer to a successful sign-in (`AuthTokenWithUserIdResponse`).
/// `token` is the wiring's opaque handle, never a Relay session token.
pub fn token_response(token: &str, user: Value) -> Response {
    Response::ok(json!({
        "token": token,
        "user_id": user["id"],
        "user": user,
    }))
}

/// Fluxer's "second factor needed" answer. Relay takes an authenticator
/// code or a one-time recovery code in the same field, so both are offered.
pub fn mfa_required(ticket: &str) -> Response {
    Response::ok(json!({
        "mfa": true,
        "ticket": ticket,
        "allowed_methods": ["totp"],
        "totp": true,
        "webauthn": false,
        "backup_codes": true,
    }))
}

/// A Relay sign-in failure in Fluxer's shape. Relay's own wording is kept.
pub fn sign_in_error(relay_message: &str) -> Response {
    if relay_message == AUTHENTICATOR_INVALID {
        return Response::error(400, "INVALID_MFA_CODE", relay_message);
    }
    Response::error(400, "INVALID_FORM_BODY", relay_message)
}

/// Why Relay refused a new password, at the field it is about. Relay answers
/// a wrong current password like an ended session.
pub fn password_error(relay_message: &str) -> Response {
    let (path, message) = if relay_message == "Sign in again" {
        ("current_password", "This is not your current password.")
    } else {
        ("new_password", relay_message)
    };
    let mut response = Response::error(400, "INVALID_FORM_BODY", message);
    response.body["errors"] = json!([{ "path": path, "message": message }]);
    response
}

/// The sessions list from each server's `GET /api/sessions` answer.
/// The id is `<server id>:<Relay's session hash>`, so a sign-out goes back
/// to the right server; the hash identifies a session, it is not a secret.
pub fn sessions(replies: &[(String, Value)]) -> Value {
    let mut out = Vec::new();
    for (server_id, reply) in replies {
        for session in reply.as_array().into_iter().flatten() {
            let Some(id) = session["id"].as_str() else {
                continue;
            };
            let current = session["current"].as_bool().unwrap_or(false);
            out.push(json!({
                "id_hash": format!("{server_id}:{id}"),
                // Relay keeps no device names, only when each one signed in.
                "client_info": {
                    "os": if current { "This PC" } else { "Another sign-in" },
                    "platform": "Relay",
                },
                "masked_ip": Value::Null,
                "approx_last_used_at": session["created_at"].as_u64().map(|s| super::iso(s.saturating_mul(1_000))),
                "current": current,
            }));
        }
    }
    Value::Array(out)
}

fn bad(message: &str) -> Plan {
    Plan::Now {
        response: Response::error(400, "INVALID_FORM_BODY", message),
        dispatches: Vec::new(),
        local_changed: false,
    }
}

fn text(body: &Value, key: &str) -> Option<String> {
    body.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
}

/// Route `/auth/...`. Every route under it answers: unknown ones with 404.
pub fn route(request: &Request, view: &View) -> Plan {
    let segments = request.segments();
    let body = &request.body;
    match (request.method.as_str(), &segments[1..]) {
        ("POST", ["login"]) => {
            let Some(login) = text(body, "login").or_else(|| text(body, "email")) else {
                return bad("Enter your Relay name");
            };
            let Some((username, host)) = parse_login(&login) else {
                return bad("Enter your Relay name, or name@server for another server");
            };
            let Some(password) = text(body, "password") else {
                return bad("Enter your password");
            };
            Plan::SignIn {
                username,
                host,
                password,
                invite: text(body, "invite_code"),
            }
        }
        ("POST", ["login", "mfa", "totp"]) => match (text(body, "ticket"), text(body, "code")) {
            (Some(ticket), Some(code)) => Plan::SecondFactor {
                ticket,
                code: code.trim().to_owned(),
            },
            _ => bad("Enter your authenticator or recovery code"),
        },
        ("POST", ["register"]) => {
            let (Some(username), Some(password)) = (text(body, "username"), text(body, "password"))
            else {
                return bad("Choose a name and a password");
            };
            let Some((username, host)) = parse_login(&username) else {
                return bad("A name cannot contain spaces");
            };
            Plan::Register {
                username,
                host,
                password,
                display_name: text(body, "global_name"),
                invite: text(body, "invite_code"),
            }
        }
        ("POST", ["logout"]) => Plan::SignOut,
        ("GET", ["sessions"]) => Plan::Relay {
            calls: view
                .ordered()
                .into_iter()
                .map(|server| RelayCall {
                    server_id: server.server_id.clone(),
                    method: Method::Get,
                    path: "/api/sessions".into(),
                    body: Value::Null,
                })
                .collect(),
            then: Then::Sessions,
            after: Vec::new(),
        },
        ("POST", ["sessions", "logout"]) => {
            let mut calls = Vec::new();
            for hash in body["session_id_hashes"].as_array().into_iter().flatten() {
                let Some((server_id, id)) = hash.as_str().and_then(|h| h.split_once(':')) else {
                    return bad("Unknown session");
                };
                if view.server(server_id).is_none() || id.is_empty() || id.contains('/') {
                    return bad("Unknown session");
                }
                calls.push(RelayCall {
                    server_id: server_id.to_owned(),
                    method: Method::Delete,
                    path: format!("/api/sessions/{id}"),
                    body: Value::Null,
                });
            }
            if calls.is_empty() {
                return bad("Choose a session to sign out");
            }
            Plan::Relay {
                calls,
                then: Then::NoContent,
                after: Vec::new(),
            }
        }
        _ => Plan::Now {
            response: Response::unsupported(&format!("{} {}", request.method, request.path)),
            dispatches: Vec::new(),
            local_changed: false,
        },
    }
}
