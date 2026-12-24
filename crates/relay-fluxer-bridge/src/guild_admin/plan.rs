//! What a REST call becomes, and how Relay's answers turn back into Fluxer's.
use super::caps::Capabilities;
use super::model::{self, AuditQuery};
use super::view::{AdminMember, CommunityView};
use crate::ids::Kind;
use crate::{Ids, Response};
use relay_protocol::{AuditEntry, CommunityRole, MediaAsset};
use serde_json::{json, Value};

/// Same five methods as `network::AdminMethod`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

/// One `network::Command::Admin` on the community's connection.
#[derive(Clone, Debug, PartialEq)]
pub struct RelayCall {
    pub method: Method,
    /// Relay server path, for example `/api/roles`.
    pub path: String,
    pub body: Value,
}

impl RelayCall {
    pub fn new(method: Method, path: impl Into<String>, body: Value) -> Self {
        Self {
            method,
            path: path.into(),
            body,
        }
    }
}

/// How the calls of one plan run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// In order; the first failure ends the plan and is the answer.
    Chain,
    /// Every call runs; `respond` sees each result (bulk uploads).
    Each,
}

/// Data the view lacks; fetch it into the view, then route the request again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetch {
    /// `GET /api/channels/{id}/permissions` for this Relay channel.
    ChannelRules(String),
    /// `GET /api/categories`.
    Categories,
}

impl Fetch {
    pub fn call(&self) -> RelayCall {
        match self {
            Fetch::ChannelRules(id) => RelayCall::new(
                Method::Get,
                format!("/api/channels/{id}/permissions"),
                Value::Null,
            ),
            Fetch::Categories => RelayCall::new(Method::Get, "/api/categories", Value::Null),
        }
    }
}

/// A report filed through Fluxer's report flow. The wiring adds the message
/// copy as evidence when `share` is set: only it can read decrypted text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub reported_user: Option<String>,
    pub message_id: Option<String>,
    pub channel_id: Option<String>,
    pub reason: String,
    pub share: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Answer at once.
    Answer(Response),
    /// Run `calls` on the connection of community `server_id`, then answer
    /// with `respond(reply, results, ..)`.
    Calls {
        server_id: String,
        calls: Vec<RelayCall>,
        mode: Mode,
        reply: Reply,
    },
    /// Fetch, store into the view, and route the same request again.
    Fetch { server_id: String, what: Fetch },
    /// `network::Command::Invite`; answer with `invites::created`.
    CreateInvite {
        server_id: String,
        channel_id: String,
        /// Uses and lifetime in seconds chosen in an open community's invite
        /// window (`network::Command::InviteWith`); `None` keeps Relay's one
        /// use for 24 hours (`network::Command::Invite`).
        limits: Option<(u32, u64)>,
    },
    /// Make an invitation for one person and send it to them in the direct
    /// conversation `to` (a Fluxer channel id).
    SendInvite { server_id: String, to: String },
    /// `network::Command::ForgetCommunity`: leave on this PC only.
    Leave { server_id: String },
    /// Start Relay's join flow for a registered invitation handle.
    Join { handle: String },
    /// A per-community notification setting change, stored on this PC.
    NotificationSettings { server_id: String, body: Value },
    /// "Reply mention preference" for this community, stored on this PC;
    /// answer with the person's own member.
    ReplyMention { server_id: String, flags: u8 },
    /// `POST /api/reports` with evidence filled by the wiring.
    Report { server_id: String, report: Report },
}

/// How to build Fluxer's answer from Relay's.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    NoContent,
    /// Guild properties, with the presentation the first call returned.
    Guild,
    /// The first result is a `CommunityRole`.
    Role,
    /// The first result is a Relay channel, conversation or category.
    Channel {
        kind: u8,
    },
    /// The member as the view shows it, with these changes applied.
    Member {
        user: String,
        roles: Option<Vec<String>>,
        timeout_until: Option<Option<String>>,
    },
    /// `GET /api/invites`.
    Invites,
    /// Relay's report queue for moderators (`GET /api/reports`), for the
    /// Relay-only Reports tab.
    Reports,
    /// `GET /api/members` then `GET /api/audit-log`.
    Bans,
    AuditLog(AuditQuery),
    /// `GET /api/webhooks`, only those of this Relay channel when set.
    Webhooks {
        channel: Option<String>,
    },
    /// One webhook: a `Webhook`, or a `WebhookSecret` (made or new secret).
    Webhook,
    /// Bulk emoji upload: `{success, failed}` from each `MediaAsset`.
    EmojiBulk {
        names: Vec<String>,
    },
    /// One uploaded sticker or emoji (`MediaAsset`).
    Expression {
        kind: &'static str,
    },
}

fn error_response(message: &str) -> Response {
    Response::error(400, "RELAY_REQUEST_FAILED", message)
}

fn asset_json(ids: &mut dyn Ids, view: &CommunityView, asset: &MediaAsset) -> Value {
    let kind = if asset.kind == "sticker" {
        Kind::Sticker
    } else {
        Kind::Emoji
    };
    let id = ids.snowflake(kind, &view.key(&asset.id), view.now_ms);
    let mut value = json!({"id": id, "name": asset.name, "animated": false, "nsfw": false});
    if asset.kind == "sticker" {
        value["description"] = json!("");
        value["tags"] = json!([]);
    }
    if let Some(owner) = view.member(&asset.owner_id) {
        value["user"] = model::user_partial(ids, view, owner);
    }
    value
}

/// Field of a webhook answer that carries Relay's secret webhook path
/// (`/api/hooks/{id}/{token}`). Never sent to the page.
pub const WEBHOOK_SECRET_FIELD: &str = "relay_secret_path";

/// Take the secret path out of a webhook answer: `(webhook snowflake, path)`.
/// The wiring keeps it in memory so "Copy address" works without the page
/// ever holding the secret.
pub fn take_webhook_secret(response: &mut Response) -> Option<(String, String)> {
    let body = response.body.as_object_mut()?;
    let path = body.remove(WEBHOOK_SECRET_FIELD)?;
    let id = body.get("id")?.as_str()?.to_owned();
    Some((id, path.as_str()?.to_owned()))
}

/// Fluxer's answer once every call of a plan has run. `results` holds one
/// entry per call that ran (with `Mode::Chain`, the wiring answers the first
/// failure itself and never calls this with an `Err`).
pub fn respond(
    reply: &Reply,
    results: &[Result<Value, String>],
    ids: &mut dyn Ids,
    view: &CommunityView,
    caps: &Capabilities,
) -> Response {
    let first = results.first().and_then(|r| r.as_ref().ok());
    match reply {
        Reply::NoContent => Response::no_content(),
        Reply::Guild => {
            let mut properties = model::properties(ids, view, caps);
            if let Some(saved) = first {
                if let Some(name) = saved["name"].as_str() {
                    properties["name"] = json!(name);
                }
                for (relay, fluxer) in [
                    ("system_channel_id", "system_channel_id"),
                    ("welcome_channel_id", "rules_channel_id"),
                ] {
                    if let Some(id) = saved[relay].as_str() {
                        properties[fluxer] = if id.is_empty() {
                            Value::Null
                        } else {
                            json!(view.channel_id(ids, id))
                        };
                    }
                }
            }
            properties["roles"] = json!(model::roles(ids, view, caps));
            Response::ok(properties)
        }
        Reply::Role => {
            match first.and_then(|v| serde_json::from_value::<CommunityRole>(v.clone()).ok()) {
                Some(role) => Response::ok(json!({
                    "id": view.role_id(ids, &role.id),
                    "name": role.name,
                    "color": role.color,
                    "position": role.position,
                    "permissions": super::perms::expand(role.permissions, caps).to_string(),
                    "hoist": false,
                    "mentionable": false,
                    "icon": null,
                    "unicode_emoji": null,
                })),
                None => error_response("Relay did not return the role"),
            }
        }
        Reply::Channel { kind } => match first {
            Some(value) => {
                let relay_id = value["id"]
                    .as_str()
                    .or_else(|| value["channel_id"].as_str())
                    .unwrap_or_default();
                if relay_id.is_empty() {
                    return error_response("Relay did not return the channel");
                }
                let parent = value["category_id"]
                    .as_str()
                    .map(|id| json!(view.channel_id(ids, id)))
                    .unwrap_or(Value::Null);
                Response::ok(json!({
                    "id": view.channel_id(ids, relay_id),
                    "guild_id": view.guild_id(ids),
                    "type": kind,
                    "name": value["name"],
                    "topic": value["topic"].as_str().filter(|t| !t.is_empty()),
                    "position": value["position"].as_i64().unwrap_or(0),
                    "parent_id": parent,
                    "rate_limit_per_user": value["slowmode_seconds"].as_u64().unwrap_or(0),
                    "nsfw": false,
                    "permission_overwrites": [],
                }))
            }
            None => error_response("Relay did not return the channel"),
        },
        Reply::Member {
            user,
            roles,
            timeout_until,
        } => match view.member(user) {
            Some(found) => {
                let mut member = model::member(ids, view, found);
                if let Some(roles) = roles {
                    member["roles"] = json!(roles);
                }
                if let Some(until) = timeout_until {
                    member["communication_disabled_until"] = json!(until);
                }
                Response::ok(member)
            }
            None => Response::error(404, "UNKNOWN_MEMBER", "This person is not a member"),
        },
        Reply::Invites => {
            let rows = first.and_then(Value::as_array).cloned().unwrap_or_default();
            let guild = model::properties(ids, view, caps);
            let channel = model::landing_channel(ids, view, None);
            let list: Vec<Value> = rows
                .iter()
                .filter_map(|row| {
                    let hash = row["id"].as_str()?;
                    let code = ids.snowflake(Kind::Invite, &view.key(hash), view.now_ms);
                    let expires = row["expires_at"].as_u64().unwrap_or(0);
                    Some(json!({
                        "code": code,
                        "type": 0,
                        "guild": {"id": guild["id"], "name": guild["name"], "icon": guild["icon"], "features": guild["features"]},
                        "channel": channel,
                        "inviter": null,
                        "uses": 0,
                        "max_uses": row["remaining_uses"],
                        "max_age": 0,
                        "temporary": false,
                        "created_at": model::UNKNOWN_TIME,
                        "expires_at": model::iso_ms(expires.saturating_mul(1000)),
                        "relay": {"label": row["label"], "remaining_uses": row["remaining_uses"], "listed": true},
                    }))
                })
                .collect();
            Response::ok(json!(list))
        }
        Reply::Reports => {
            let rows: Vec<relay_protocol::UserReport> = first
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let person = |ids: &mut dyn Ids, id: &str| match view.member(id) {
                Some(user) => model::user_partial(ids, view, user),
                None => json!({"id": null, "username": "Former member", "global_name": null}),
            };
            let list: Vec<Value> = rows
                .iter()
                .map(|report| {
                    let channel = report
                        .channel_id
                        .as_deref()
                        .and_then(|id| view.bootstrap.channels.iter().find(|c| c.id == id))
                        .map(|c| c.name.clone());
                    json!({
                        "id": report.id,
                        "reporter": person(ids, &report.reporter_id),
                        "reported": person(ids, &report.reported_id),
                        "reason": report.reason,
                        "evidence": report.evidence,
                        "message_copy": report.message_copy,
                        "about_message": report.message_id.is_some(),
                        "channel_name": channel,
                        "created_at": report.created_at,
                        "resolved": report.resolved,
                    })
                })
                .collect();
            Response::ok(json!(list))
        }
        Reply::Bans => {
            let members: Vec<AdminMember> = results
                .first()
                .and_then(|r| r.as_ref().ok())
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let audit: Vec<AuditEntry> = results
                .get(1)
                .and_then(|r| r.as_ref().ok())
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            Response::ok(json!(model::bans(ids, view, &members, &audit)))
        }
        Reply::AuditLog(query) => {
            let entries: Vec<AuditEntry> = first
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            Response::ok(model::audit_log(ids, view, &entries, query))
        }
        Reply::Webhooks { channel } => {
            let rows = first.and_then(Value::as_array).cloned().unwrap_or_default();
            let list: Vec<Value> = rows
                .iter()
                .filter(|hook| {
                    channel
                        .as_deref()
                        .is_none_or(|c| hook["channel_id"].as_str() == Some(c))
                })
                .map(|hook| model::webhook(ids, view, hook))
                .collect();
            Response::ok(json!(list))
        }
        Reply::Webhook => match first {
            Some(value) => {
                let hook = if value.get("webhook").is_some() {
                    &value["webhook"]
                } else {
                    value
                };
                let mut out = model::webhook(ids, view, hook);
                if let Some(path) = value["path"].as_str() {
                    // Shown once. The wiring lifts it out with
                    // `take_webhook_secret` before the page sees the answer.
                    out[WEBHOOK_SECRET_FIELD] = json!(path);
                }
                Response::ok(out)
            }
            None => error_response("Relay did not return the webhook"),
        },
        Reply::EmojiBulk { names } => {
            let mut success = Vec::new();
            let mut failed = Vec::new();
            for (index, name) in names.iter().enumerate() {
                match results.get(index) {
                    Some(Ok(value)) => match serde_json::from_value::<MediaAsset>(value.clone()) {
                        Ok(asset) => success.push(asset_json(ids, view, &asset)),
                        Err(_) => failed
                            .push(json!({"name": name, "error": "Relay did not return the emoji"})),
                    },
                    Some(Err(error)) => failed.push(json!({"name": name, "error": error})),
                    None => failed.push(json!({"name": name, "error": "Not sent"})),
                }
            }
            Response::ok(json!({"success": success, "failed": failed}))
        }
        Reply::Expression { kind } => {
            match first.and_then(|v| serde_json::from_value::<MediaAsset>(v.clone()).ok()) {
                Some(asset) if asset.kind == *kind => Response::ok(asset_json(ids, view, &asset)),
                _ => error_response("Relay did not return the image"),
            }
        }
    }
}
