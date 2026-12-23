//! REST routes of the people area, as plans.
//!
//! [`route`] answers what the bridge already knows at once ([`Plan::Now`]),
//! and turns the rest into Relay calls for the wiring to send. The wiring
//! sends each [`RelayCall`] as `network::Command::Admin` on the named
//! server, waits for every `AdminResult`, then finishes as [`Then`] says.
//! Any `RequestFailed` answers with Relay's error text in Fluxer's shape.

use super::{
    can_message, channels, is_friends_service, local, presence, relationships, users, View,
};
use crate::ids::Kind;
use crate::{Dispatch, Ids, Request, Response};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

/// One call to a Relay server route, sent with that server's session.
#[derive(Clone, Debug, PartialEq)]
pub struct RelayCall {
    pub server_id: String,
    pub method: Method,
    /// Starts with `/api/`.
    pub path: String,
    pub body: Value,
}

/// How to answer the client once every [`RelayCall`] of a plan succeeded.
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    /// Answer 204. The replies are `SocialState`s: rebuild the list with
    /// [`relationships::list`], then send [`relationships::diff`].
    Social,
    /// Answer 204.
    NoContent,
    /// Answer 200 with this body.
    Body(Value),
    /// The reply is the new group's `ConversationInfo`: answer with
    /// [`created_group`] and send `CHANNEL_CREATE` with the same value.
    GroupCreated { name: String },
    /// Answer with [`group_reply`] for this group, showing this name.
    GroupRenamed { channel_id: String, name: String },
    /// The replies are each server's `GET /api/sessions`: answer with
    /// `auth::sessions` over `(server id, reply)` pairs.
    Sessions,
    /// Relay ends every session when a password changes, this one included:
    /// sign in again on that server with the new password, so the person
    /// stays signed in here, and answer as a sign-in does.
    PasswordChanged { password: String },
}

/// A picture change from `PATCH /users/@me`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AvatarChange {
    #[default]
    Keep,
    Remove,
    /// Decoded image bytes from Fluxer's base64 data URL.
    Set(Vec<u8>),
}

/// `PATCH /users/@me`, in Relay's terms. `None` keeps the current value.
/// The wiring sends `Command::SaveProfile` to every server in `servers`
/// (filling unchanged fields from the person's current profile there) and the
/// banner with `PUT/DELETE /api/assets/profile_banner/<user id>`, then answers
/// with the new `users::private` and sends `USER_UPDATE`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileEdit {
    pub servers: Vec<String>,
    pub display_name: Option<String>,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub accent: Option<u32>,
    pub avatar: AvatarChange,
    pub banner: AvatarChange,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Answer at once. `local_changed`: save the local file (and, after a
    /// notification setting changed, write `local::policies` into Relay's
    /// preferences).
    Now {
        response: Response,
        dispatches: Vec<Dispatch>,
        local_changed: bool,
    },
    /// Send these calls; on success finish as `then` says and send `after`.
    Relay {
        calls: Vec<RelayCall>,
        then: Then,
        after: Vec<Dispatch>,
    },
    SaveProfile(Box<ProfileEdit>),
    /// `Command::Auth` on the server at `host` (or the community used last
    /// when `None`). On success answer with `auth::token_response`; when
    /// Relay answers `auth::AUTHENTICATOR_REQUIRED`, keep the attempt in Rust
    /// under a new ticket and answer `auth::mfa_required(ticket)`.
    SignIn {
        username: String,
        host: Option<String>,
        password: String,
        invite: Option<String>,
    },
    /// Repeat the sign-in kept under `ticket` with this authenticator or
    /// recovery code as `second_factor`.
    SecondFactor {
        ticket: String,
        code: String,
    },
    /// `Command::Auth` with `register: true`. Relay needs an invitation to
    /// join a community; without one the answer is Relay's own error.
    Register {
        username: String,
        host: Option<String>,
        password: String,
        display_name: Option<String>,
        invite: Option<String>,
    },
    /// `Command::Logout`, then `AUTH_SESSION_CHANGE`. Remembered logins are
    /// handled by Relay's own keep/forget choice, not here.
    SignOut,
}

fn now(response: Response) -> Plan {
    Plan::Now {
        response,
        dispatches: Vec::new(),
        local_changed: false,
    }
}

fn bad(message: &str) -> Plan {
    now(Response::error(400, "BAD_REQUEST", message))
}

fn not_found(what: &str) -> Plan {
    now(Response::error(404, "UNKNOWN_USER", what))
}

fn call(server_id: &str, method: Method, path: String, body: Value) -> RelayCall {
    RelayCall {
        server_id: server_id.to_owned(),
        method,
        path,
        body,
    }
}

/// Route one REST call. `None` when the path is not this area's.
///
/// Owns `/auth/...`, `/users/...` and `/relationships/...` (but not the
/// messaging area's read-state, mention and saved-message routes), plus `/channels/{id}...` when
/// `{id}` is a DM or group (other channels are left to the messaging area).
/// `local` is changed in place for local-only routes; save it when the plan
/// says `local_changed`.
pub fn route(
    request: &Request,
    ids: &mut dyn Ids,
    view: &View,
    local: &mut local::Local,
) -> Option<Plan> {
    let segments = request.segments();
    let method = request.method.as_str();
    match segments.as_slice() {
        ["users", "@me"] => Some(match method {
            "GET" => match own_server(view) {
                Some(server) => now(Response::ok(users::private(ids, view, server, false))),
                None => now(Response::error(401, "UNAUTHORIZED", "Not signed in")),
            },
            "PATCH" => match request.body.get("mention_flags") {
                Some(flags) => reply_mention(flags, &request.body, ids, view, local),
                None => profile_edit(&request.body, view),
            },
            _ => method_not_allowed(),
        }),
        ["users", "@me", "settings"] => Some(match method {
            "GET" => now(Response::ok(settings(view, local))),
            "PATCH" => settings_patch(&request.body, view, local),
            _ => method_not_allowed(),
        }),
        ["users", "@me", "guilds", guild, "settings"] => Some(match method {
            "PATCH" => match local.patch_guild_settings(guild, &request.body) {
                Ok(value) => Plan::Now {
                    response: Response::ok(value.clone()),
                    dispatches: vec![Dispatch {
                        event: "USER_GUILD_SETTINGS_UPDATE",
                        data: value,
                    }],
                    local_changed: true,
                },
                Err(message) => bad(&message),
            },
            "GET" => now(Response::ok(local.guild_settings(guild))),
            _ => method_not_allowed(),
        }),
        ["users", "@me", "password"] => Some(match method {
            "POST" => change_password(&request.body, view),
            _ => method_not_allowed(),
        }),
        ["users", "@me", "relationships"] => Some(match method {
            "GET" => now(Response::ok(Value::Array(relationships::list(ids, view)))),
            "POST" => request_by_name(&request.body, view),
            _ => method_not_allowed(),
        }),
        ["users", "@me", "relationships", user] => {
            Some(relationship(method, user, &request.body, ids, view, local))
        }
        ["users", "@me", "notes", user] if method == "PUT" => {
            let note = request.body["note"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_owned();
            if note.chars().count() > 256 {
                return Some(bad("A note can be up to 256 characters"));
            }
            if note.is_empty() {
                local.notes.remove(*user);
            } else {
                local.notes.insert((*user).to_owned(), note.clone());
            }
            Some(Plan::Now {
                response: Response::no_content(),
                dispatches: vec![Dispatch {
                    event: "USER_NOTE_UPDATE",
                    data: json!({ "id": user, "note": note }),
                }],
                local_changed: true,
            })
        }
        ["users", "@me", "channels"] => Some(match method {
            "POST" => open_private(&request.body, ids, view, local),
            "GET" => now(Response::ok(Value::Array(channels::list(ids, view)))),
            _ => method_not_allowed(),
        }),
        ["users", "@me", "channels", channel, "pin"] => Some(match method {
            "PUT" | "DELETE" => {
                if channels::resolve(ids, channel).is_none() {
                    return Some(now(Response::error(
                        404,
                        "UNKNOWN_CHANNEL",
                        "Unknown conversation",
                    )));
                }
                local.pinned_dms.retain(|id| id != channel);
                if method == "PUT" {
                    local.pinned_dms.push((*channel).to_owned());
                }
                Plan::Now {
                    response: Response::no_content(),
                    dispatches: vec![Dispatch {
                        event: "USER_PINNED_DMS_UPDATE",
                        data: json!(local.pinned_dms),
                    }],
                    local_changed: true,
                }
            }
            _ => method_not_allowed(),
        }),
        ["users", user, "profile"] if method == "GET" => Some(profile(user, ids, view)),
        ["users", "check-tag"] => Some(now(Response::ok(json!({ "taken": false })))),
        // Relay has no profile badges: nothing to show or hide.
        ["users", "@me", "profile-badges", "preview"] => Some(now(Response::ok(
            json!({ "profile_badges": [], "own_badges": [] }),
        ))),
        // Read state, the mentions inbox, saved messages and saved media
        // belong to the messaging area.
        ["users", "@me", "mentions" | "saved-messages" | "preload-messages", ..]
        | ["users", _, "memes", ..]
        | ["users", _, "favorite-gifs", ..]
        | ["read-states", ..] => None,
        ["auth", ..] => Some(super::auth::route(request, view)),
        ["users", ..] | ["relationships", ..] => Some(now(Response::unsupported(&format!(
            "{} {}",
            request.method, request.path
        )))),
        // The DM or group itself and its members. Messages, typing, pins and
        // calls in it belong to the messaging and voice areas.
        ["channels", channel, rest @ ..]
            if matches!(rest, [] | ["recipients", _])
                && matches!(method, "PATCH" | "DELETE" | "PUT") =>
        {
            let target = channels::resolve(ids, channel)?;
            Some(private_channel(
                method,
                channel,
                &target,
                rest,
                &request.body,
                ids,
                view,
                local,
            ))
        }
        _ => None,
    }
}

fn method_not_allowed() -> Plan {
    now(Response::error(
        405,
        "METHOD_NOT_ALLOWED",
        "Method not allowed",
    ))
}

/// The server whose account is "the person" for `/users/@me`.
fn own_server<'a>(view: &View<'a>) -> Option<&'a relay_protocol::Bootstrap> {
    view.friends_service()
        .or_else(|| view.servers.first().copied())
}

fn settings(view: &View, local: &local::Local) -> Value {
    let own = presence::own(view);
    let status = own
        .map(|p| presence::to_fluxer(&p.status))
        .unwrap_or("online");
    let custom = own.map(presence::custom_status).unwrap_or(Value::Null);
    local.user_settings(status, custom)
}

fn settings_patch(body: &Value, view: &View, local: &mut local::Local) -> Plan {
    let before = local.clone();
    let changed = match local.patch_settings(body) {
        Ok(changed) => changed,
        Err(message) => return bad(&message),
    };
    let touches_presence = ["status", "custom_status"]
        .iter()
        .any(|key| body.get(*key).is_some());
    if !touches_presence {
        let value = settings(view, local);
        return Plan::Now {
            response: Response::ok(value.clone()),
            dispatches: vec![Dispatch {
                event: "USER_SETTINGS_UPDATE",
                data: value,
            }],
            local_changed: !changed.is_empty(),
        };
    }
    let now_s = view.now_ms / 1_000;
    let wanted = match presence::wanted(body, now_s) {
        Ok(wanted) => wanted,
        Err(message) => {
            *local = before;
            return bad(&message);
        }
    };
    let calls: Vec<_> = presence::bodies(view, &wanted)
        .into_iter()
        .map(|(server, body)| {
            call(
                &server,
                Method::Put,
                "/api/presence".into(),
                serde_json::to_value(body).unwrap_or(Value::Null),
            )
        })
        .collect();
    if calls.is_empty() {
        *local = before;
        return bad("Sign in to a Relay server that keeps a status first");
    }
    // What the client will see once the servers accept it.
    let mut value = settings(view, local);
    if let Some(status) = &wanted.status {
        value["status"] = json!(presence::to_fluxer(status));
    }
    if let Some((text, expires)) = &wanted.text {
        value["custom_status"] = presence::custom_status(&relay_protocol::UserPresence {
            text: text.clone(),
            expires_at: *expires,
            ..Default::default()
        });
    }
    Plan::Relay {
        calls,
        then: Then::Body(value.clone()),
        after: vec![Dispatch {
            event: "USER_SETTINGS_UPDATE",
            data: value,
        }],
    }
}

/// Gateway opcode 3 from the client. Answered with nothing; the servers'
/// next bootstraps carry the change to everyone.
pub fn presence_update(data: &Value, view: &View) -> Result<Vec<RelayCall>, String> {
    let wanted = presence::wanted(data, view.now_ms / 1_000)?;
    Ok(presence::bodies(view, &wanted)
        .into_iter()
        .map(|(server, body)| {
            call(
                &server,
                Method::Put,
                "/api/presence".into(),
                serde_json::to_value(body).unwrap_or(Value::Null),
            )
        })
        .collect())
}

/// `POST /users/@me/relationships {username}`: a friend request by Relay name.
fn request_by_name(body: &Value, view: &View) -> Plan {
    let Some(server) = view.friends_service() else {
        return bad("Sign in to your Relay account to add friends by name");
    };
    let handle = body["username"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .trim_start_matches('@')
        .to_ascii_lowercase();
    // Same rule as the Friends service (`people.rs`), so the person gets the
    // answer without a round trip.
    if !(3..=24).contains(&handle.len())
        || !handle
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return bad("Enter your friend's exact Relay name, for example @alex.");
    }
    Plan::Relay {
        calls: vec![call(
            &server.server_id,
            Method::Post,
            "/api/people/requests".into(),
            json!({ "handle": handle }),
        )],
        then: Then::Social,
        after: Vec::new(),
    }
}

fn relationship(
    method: &str,
    user: &str,
    body: &Value,
    ids: &mut dyn Ids,
    view: &View,
    local: &mut local::Local,
) -> Plan {
    let Some((server_id, peer)) = view.relay_user(ids, user) else {
        return not_found("Unknown user");
    };
    let Some(server) = view.server(&server_id) else {
        return not_found("That person's server is not connected");
    };
    let current = relationships::kind_on(server, &peer);
    let social = |method: Method, path: String| Plan::Relay {
        calls: vec![call(&server_id, method, path, Value::Null)],
        then: Then::Social,
        after: Vec::new(),
    };
    match method {
        // Send a request, or accept one: Relay accepts by requesting back.
        "POST" => social(Method::Post, format!("/api/friends/{peer}")),
        "PUT" if body["type"].as_u64() == Some(u64::from(relationships::BLOCKED)) => {
            social(Method::Post, format!("/api/blocks/{peer}"))
        }
        "PUT" => social(Method::Post, format!("/api/friends/{peer}")),
        "DELETE" if current == Some(relationships::BLOCKED) => {
            social(Method::Delete, format!("/api/blocks/{peer}"))
        }
        "DELETE" => social(Method::Delete, format!("/api/friends/{peer}")),
        "PATCH" => {
            let Some(kind) = current else {
                return not_found("No relationship with this person");
            };
            let nickname = body["nickname"].as_str().map(str::trim).unwrap_or_default();
            if nickname.chars().count() > 32 {
                return bad("A nickname can be up to 32 characters");
            }
            if nickname.is_empty() {
                local.nicknames.remove(user);
            } else {
                local.nicknames.insert(user.to_owned(), nickname.to_owned());
            }
            let row = relationships::list(ids, &view.with_local(local))
                .into_iter()
                .find(|r| r["id"] == user)
                .unwrap_or_else(|| json!({ "id": user, "type": kind }));
            Plan::Now {
                response: Response::no_content(),
                dispatches: vec![Dispatch {
                    event: "RELATIONSHIP_UPDATE",
                    data: row,
                }],
                local_changed: true,
            }
        }
        _ => method_not_allowed(),
    }
}

fn profile(user: &str, ids: &mut dyn Ids, view: &View) -> Plan {
    let (server_id, user_id) = if user == "@me" || user == view.own_user {
        match own_server(view) {
            Some(server) => (server.server_id.clone(), server.user.id.clone()),
            None => return not_found("Not signed in"),
        }
    } else {
        match view.relay_user(ids, user) {
            Some(found) => found,
            None => return not_found("Unknown user"),
        }
    };
    let (Some(server), Some(person)) = (view.server(&server_id), view.member(&server_id, &user_id))
    else {
        return not_found("Unknown user");
    };
    // Relay's people belong to one server each, so the community this person
    // is from is the one both are in. The person's own profile lists none.
    let own = user_id == server.user.id;
    let mutual = if own || super::is_friends_service(server) {
        Vec::new()
    } else {
        vec![ids.snowflake(Kind::Community, &server_id, view.now_ms)]
    };
    now(Response::ok(users::profile(
        ids, view, server, person, &mutual,
    )))
}

/// The page's Change password dialog, which asks for the current password too
/// (patch `window/`): Relay checks it on the server.
fn change_password(body: &Value, view: &View) -> Plan {
    let text = |key: &str| body[key].as_str().unwrap_or_default();
    let (current, new) = (text("current_password"), text("new_password"));
    if current.is_empty() {
        return bad("Enter your current password");
    }
    if !(10..=256).contains(&new.len()) {
        return bad("Choose a password of 10 to 256 characters");
    }
    Plan::Relay {
        calls: view
            .ordered()
            .into_iter()
            .map(|server| RelayCall {
                server_id: server.server_id.clone(),
                method: Method::Patch,
                path: "/api/password".into(),
                body: json!({ "current_password": current, "new_password": new }),
            })
            .collect(),
        then: Then::PasswordChanged {
            password: new.to_owned(),
        },
        after: Vec::new(),
    }
}

/// "Reply mention preference" of the account, kept on this PC. The window
/// sends it on its own.
fn reply_mention(
    flags: &Value,
    body: &Value,
    ids: &mut dyn Ids,
    view: &View,
    local: &mut local::Local,
) -> Plan {
    let (Some(flags), Some(1)) = (
        local::mention_flags(flags),
        body.as_object().map(|body| body.len()),
    ) else {
        return bad("mention_flags must be 0, 1 or 2, and sent alone");
    };
    let Some(server) = own_server(view) else {
        return now(Response::error(401, "UNAUTHORIZED", "Not signed in"));
    };
    local.set_reply_mention("@me", flags);
    let mut user = users::private(ids, view, server, false);
    user["mention_flags"] = json!(flags);
    Plan::Now {
        response: Response::ok(user.clone()),
        dispatches: vec![Dispatch {
            event: "USER_UPDATE",
            data: user,
        }],
        local_changed: true,
    }
}

fn profile_edit(body: &Value, view: &View) -> Plan {
    for refused in [
        "username",
        "discriminator",
        "email",
        "new_password",
        "password",
    ] {
        if body.get(refused).is_some() {
            return bad("Relay names and passwords are changed in Relay's own account settings");
        }
    }
    let text = |key: &str| {
        body.get(key)
            .map(|v| v.as_str().unwrap_or_default().trim().to_owned())
    };
    let pronouns = text("pronouns");
    if pronouns.as_ref().is_some_and(|p| p.chars().count() > 32) {
        return bad("Pronouns can be up to 32 characters");
    }
    let display_name = text("global_name");
    if display_name
        .as_ref()
        .is_some_and(|n| n.chars().count() > 32)
    {
        return bad("A display name can be up to 32 characters");
    }
    let accent = match body.get("accent_color") {
        None => None,
        Some(Value::Null) => Some(relay_protocol::ProfileAppearance::default().accent),
        Some(value) => match value.as_u64().filter(|v| *v <= 0xff_ffff) {
            Some(v) => Some(v as u32),
            None => return bad("accent_color must be a colour from 0 to 16777215"),
        },
    };
    let picture = |key: &str| -> Result<AvatarChange, Plan> {
        match body.get(key) {
            None => Ok(AvatarChange::Keep),
            Some(Value::Null) => Ok(AvatarChange::Remove),
            Some(Value::String(data)) => decode_data_url(data)
                .map(AvatarChange::Set)
                .ok_or_else(|| bad("The picture could not be read")),
            Some(_) => Err(bad("The picture could not be read")),
        }
    };
    let avatar = match picture("avatar") {
        Ok(change) => change,
        Err(plan) => return plan,
    };
    let banner = match picture("banner") {
        Ok(change) => change,
        Err(plan) => return plan,
    };
    // The profile looks the same on every server the person is on.
    let servers = view
        .ordered()
        .into_iter()
        .map(|server| server.server_id.clone())
        .collect();
    Plan::SaveProfile(Box::new(ProfileEdit {
        servers,
        display_name,
        bio: text("bio"),
        pronouns,
        accent,
        avatar,
        banner,
    }))
}

/// `POST /users/@me/channels`: open a DM, or make a group.
fn open_private(body: &Value, ids: &mut dyn Ids, view: &View, local: &mut local::Local) -> Plan {
    if let Some(recipient) = body["recipient_id"].as_str() {
        let Some((server_id, peer)) = view.relay_user(ids, recipient) else {
            return not_found("Unknown user");
        };
        let Some(server) = view.server(&server_id) else {
            return not_found("That person's server is not connected");
        };
        if !can_message(server, &peer) {
            return now(Response::error(
                403,
                "CANNOT_SEND_MESSAGES_TO_USER",
                "You can message only friends here. Add them as a friend first.",
            ));
        }
        let key = super::user_key(&server_id, &peer);
        let listed = channels::direct_keys(view)
            .iter()
            .any(|(s, p)| *s == server_id && *p == peer);
        local.closed_dms.remove(&key);
        local.opened_dms.entry(key).or_insert(view.now_ms);
        let after = view.with_local(local);
        let Some(channel) = channels::direct(ids, &after, &server_id, &peer) else {
            return not_found("Unknown user");
        };
        return Plan::Now {
            response: Response::ok(channel.clone()),
            dispatches: if listed {
                Vec::new()
            } else {
                vec![Dispatch {
                    event: "CHANNEL_CREATE",
                    data: channel,
                }]
            },
            local_changed: true,
        };
    }
    let Some(recipients) = body["recipients"].as_array() else {
        return bad("Choose who to talk to");
    };
    let Some(server) = view.friends_service() else {
        return bad("Groups need your Relay account. Sign in to Friends first.");
    };
    let mut members = Vec::new();
    let mut names = Vec::new();
    for recipient in recipients {
        let Some((server_id, peer)) = recipient.as_str().and_then(|r| view.relay_user(ids, r))
        else {
            return not_found("Unknown user");
        };
        if server_id != server.server_id || !can_message(server, &peer) {
            return bad("Add a friend before inviting them into a group");
        }
        if !members.contains(&peer) {
            if let Some(user) = view.member(&server_id, &peer) {
                let display = user.profile.display_name.trim();
                names.push(if display.is_empty() {
                    user.username.clone()
                } else {
                    display.to_owned()
                });
            }
            members.push(peer);
        }
    }
    if members.is_empty() || members.len() + 1 > relay_protocol::PEOPLE_GROUP_MAX_MEMBERS {
        return bad("Invite between 1 and 7 friends to a group of up to 8 people");
    }
    let name: String = names.join(", ").chars().take(64).collect();
    let name = if name.trim().is_empty() {
        "Group".to_owned()
    } else {
        name
    };
    Plan::Relay {
        calls: vec![call(
            &server.server_id,
            Method::Post,
            "/api/conversations".into(),
            json!({ "name": name, "kind": "group", "member_ids": members }),
        )],
        then: Then::GroupCreated { name },
        after: Vec::new(),
    }
}

/// The client's channel for a group the Friends service just created. Only
/// the person is in it until the invited friends accept.
pub fn created_group(ids: &mut dyn Ids, view: &View, reply: &Value, name: &str) -> Option<Value> {
    let channel_id = reply["channel_id"].as_str()?;
    view.friends_service()?;
    Some(json!({
        "id": ids.snowflake(Kind::GroupDm, channel_id, view.now_ms),
        "type": channels::GROUP_DM,
        "name": name,
        "icon": Value::Null,
        "owner_id": view.own_user,
        "last_message_id": Value::Null,
        "recipients": [],
    }))
}

/// A group's channel as the client should see it after a rename.
pub fn group_reply(ids: &mut dyn Ids, view: &View, channel_id: &str, name: &str) -> Option<Value> {
    let mut channel = channels::group(ids, view, channel_id)?;
    channel["name"] = json!(name);
    Some(channel)
}

#[allow(clippy::too_many_arguments)]
fn private_channel(
    method: &str,
    snowflake: &str,
    target: &channels::Private,
    rest: &[&str],
    body: &Value,
    ids: &mut dyn Ids,
    view: &View,
    local: &mut local::Local,
) -> Plan {
    match (target, method, rest) {
        // Closing a DM only hides it here; Relay keeps the conversation.
        (channels::Private::Direct { server_id, peer_id }, "DELETE", []) => {
            let key = super::user_key(server_id, peer_id);
            local.opened_dms.remove(&key);
            local.closed_dms.insert(key);
            local.pinned_dms.retain(|id| id != snowflake);
            Plan::Now {
                response: Response::no_content(),
                dispatches: vec![Dispatch {
                    event: "CHANNEL_DELETE",
                    data: json!({ "id": snowflake, "type": channels::DM }),
                }],
                local_changed: true,
            }
        }
        (channels::Private::Direct { .. }, ..) => {
            now(Response::unsupported("this action on a direct message"))
        }
        (channels::Private::Group { channel_id }, "PATCH", []) => {
            if body.get("icon").is_some_and(|icon| !icon.is_null()) {
                return bad("Relay groups have no picture yet");
            }
            let Some(name) = body["name"].as_str().map(str::trim) else {
                return bad("Nothing to change");
            };
            if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
                return bad("A group name can be 1 to 64 characters");
            }
            group_call(
                view,
                Method::Patch,
                format!("/api/conversations/{channel_id}"),
                json!({ "name": name }),
            )
            .map(|call| Plan::Relay {
                calls: vec![call],
                then: Then::GroupRenamed {
                    channel_id: channel_id.clone(),
                    name: name.to_owned(),
                },
                after: Vec::new(),
            })
            .unwrap_or_else(|plan| plan)
        }
        (channels::Private::Group { channel_id }, "DELETE", []) => {
            local.pinned_dms.retain(|id| id != snowflake);
            group_call(
                view,
                Method::Delete,
                format!("/api/conversations/{channel_id}"),
                Value::Null,
            )
            .map(|call| Plan::Relay {
                calls: vec![call],
                then: Then::NoContent,
                after: vec![Dispatch {
                    event: "CHANNEL_DELETE",
                    data: json!({ "id": snowflake, "type": channels::GROUP_DM }),
                }],
            })
            .unwrap_or_else(|plan| plan)
        }
        (channels::Private::Group { channel_id }, "PUT", ["recipients", user]) => {
            let Some(server) = view.friends_service() else {
                return bad("Groups need your Relay account");
            };
            match view.relay_user(ids, user) {
                Some((server_id, peer))
                    if server_id == server.server_id && can_message(server, &peer) =>
                {
                    group_call(
                        view,
                        Method::Post,
                        format!("/api/conversations/{channel_id}/invitations"),
                        json!({ "user_id": peer }),
                    )
                    .map(|call| Plan::Relay {
                        calls: vec![call],
                        then: Then::NoContent,
                        after: Vec::new(),
                    })
                    .unwrap_or_else(|plan| plan)
                }
                _ => bad("Add a friend before inviting them into a group"),
            }
        }
        (channels::Private::Group { channel_id }, "DELETE", ["recipients", user]) => {
            let Some(server) = view.friends_service() else {
                return bad("Groups need your Relay account");
            };
            let me = &server.user.id;
            let peer = if *user == view.own_user || *user == "@me" {
                me.clone()
            } else {
                match view.relay_user(ids, user) {
                    Some((server_id, peer)) if server_id == server.server_id => peer,
                    _ => return not_found("Unknown user"),
                }
            };
            if &peer == me {
                return private_channel("DELETE", snowflake, target, &[], body, ids, view, local);
            }
            let waiting = server
                .group_invitations_sent
                .iter()
                .any(|s| &s.channel_id == channel_id && s.invitee_id == peer);
            let request = if waiting {
                group_call(
                    view,
                    Method::Delete,
                    format!("/api/conversations/{channel_id}/invitations/{peer}"),
                    Value::Null,
                )
            } else {
                let Some(info) = server
                    .conversations
                    .iter()
                    .find(|c| &c.channel_id == channel_id)
                else {
                    return now(Response::error(404, "UNKNOWN_CHANNEL", "Unknown group"));
                };
                if &info.owner_id != me {
                    return now(Response::error(
                        403,
                        "MISSING_PERMISSIONS",
                        "Only the group's owner can remove people",
                    ));
                }
                let rest: Vec<_> = info
                    .member_ids
                    .iter()
                    .filter(|m| **m != peer)
                    .cloned()
                    .collect();
                group_call(
                    view,
                    Method::Patch,
                    format!("/api/conversations/{channel_id}"),
                    json!({ "member_ids": rest }),
                )
            };
            request
                .map(|call| Plan::Relay {
                    calls: vec![call],
                    then: Then::NoContent,
                    after: Vec::new(),
                })
                .unwrap_or_else(|plan| plan)
        }
        // Messages, typing, pins and calls in DMs and groups belong to the
        // messaging and voice areas: say "not mine" by answering nothing.
        _ => now(Response::unsupported("this action on a group")),
    }
}

fn group_call(view: &View, method: Method, path: String, body: Value) -> Result<RelayCall, Plan> {
    match view.friends_service() {
        Some(server) if is_friends_service(server) => {
            Ok(call(&server.server_id, method, path, body))
        }
        _ => Err(bad("Groups need your Relay account")),
    }
}

/// Decode `data:<type>;base64,<data>` (or bare base64) as Fluxer sends
/// pictures. `None` when it is not valid base64 or not a picture type.
pub fn decode_data_url(text: &str) -> Option<Vec<u8>> {
    let data = match text.strip_prefix("data:") {
        Some(rest) => {
            let (kind, data) = rest.split_once(',')?;
            if !kind.ends_with(";base64") || !kind.starts_with("image/") {
                return None;
            }
            data
        }
        None => text,
    };
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0;
    let mut padding = 0;
    for byte in data.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => {
                padding += 1;
                continue;
            }
            b'\r' | b'\n' | b' ' => continue,
            _ => return None,
        };
        if padding > 0 {
            return None;
        }
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    (!out.is_empty() && padding <= 2).then_some(out)
}
