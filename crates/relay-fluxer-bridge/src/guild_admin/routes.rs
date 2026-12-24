//! Fluxer REST routes of this area. Table: `docs/fluxer-ui/server-admin-mapping.md` §4.
use super::caps::Capabilities;
use super::invites::{Handles, Origin};
use super::model::{self, channel_type, AuditQuery};
use super::perms::{self, fluxer};
use super::plan::{Fetch, Method, Mode, Plan, RelayCall, Reply, Report};
use super::reports;
use super::view::{CommunityView, RoleRef};
use crate::ids::Kind;
use crate::{Ids, Request, Response};
use relay_protocol::{
    CommunityRole, User, PERMISSION_CHANNELS, PERMISSION_JOIN, PERMISSION_READ, PERMISSION_SEND,
    PERMISSION_STREAM,
};
use serde_json::{json, Value};

fn answer(response: Response) -> Option<Plan> {
    Some(Plan::Answer(response))
}

fn missing(what: &str) -> Option<Plan> {
    answer(Response::unsupported(what))
}

fn forbidden(code: &str, message: &str) -> Option<Plan> {
    answer(Response::error(403, code, message))
}

fn bad(message: &str) -> Option<Plan> {
    answer(Response::error(400, "INVALID_FORM_BODY", message))
}

fn calls(view: &CommunityView, calls: Vec<RelayCall>, reply: Reply) -> Option<Plan> {
    Some(Plan::Calls {
        server_id: view.server_id().to_owned(),
        calls,
        mode: Mode::Chain,
        reply,
    })
}

fn one(
    view: &CommunityView,
    method: Method,
    path: String,
    body: Value,
    reply: Reply,
) -> Option<Plan> {
    calls(view, vec![RelayCall::new(method, path, body)], reply)
}

/// `data:image/png;base64,AAAA` or plain base64 to plain base64.
pub fn base64_payload(value: &str) -> &str {
    match value.split_once(";base64,") {
        Some((head, data)) if head.starts_with("data:") => data,
        _ => value,
    }
}

fn find_guild<'v, 'a>(
    views: &'v [CommunityView<'a>],
    ids: &mut dyn Ids,
    guild: &str,
) -> Option<&'v CommunityView<'a>> {
    views.iter().find(|view| view.guild_id(ids) == guild)
}

/// The community a channel or category snowflake belongs to, and its Relay id.
fn find_channel<'v, 'a>(
    views: &'v [CommunityView<'a>],
    ids: &dyn Ids,
    channel: &str,
) -> Option<(&'v CommunityView<'a>, String)> {
    views
        .iter()
        .find_map(|view| view.relay_channel(ids, channel).map(|id| (view, id)))
}

/// Entry point. `None` when the path is not this area's.
pub fn route(
    request: &Request,
    ids: &mut dyn Ids,
    views: &[CommunityView],
    handles: &mut Handles,
) -> Option<Plan> {
    let segments = request.segments();
    let method = request.method.as_str();
    match segments.as_slice() {
        ["guilds"] if method == "POST" => answer(Response::error(
            400,
            "RELAY_HOST_FLOW",
            "A new Relay community is hosted from Relay's own host screen",
        )),
        ["guilds", guild, rest @ ..] => {
            let Some(view) = find_guild(views, ids, guild) else {
                return answer(Response::error(404, "UNKNOWN_GUILD", "Unknown community"));
            };
            guild_route(request, ids, view, rest)
        }
        ["channels", channel, rest @ ..] => {
            let (view, relay_id) = find_channel(views, ids, channel)?;
            channel_route(request, ids, view, &relay_id, rest)
        }
        ["invites", code] => invite_route(request, ids, views, handles, code),
        ["invites", _, "visit"] => missing("community visits"),
        ["webhooks", hook, rest @ ..] => webhook_route(request, ids, views, hook, rest),
        ["reports", "flows", target] if method == "GET" => {
            let encrypted = views
                .iter()
                .any(|v| Capabilities::of(v.bootstrap).encrypted);
            answer(Response::ok(reports::flow(target, encrypted)))
        }
        ["reports", "flows", target, "submissions"] if method == "POST" => {
            report_route(request, ids, views, target)
        }
        ["reports", ..] => missing("this kind of report"),
        ["users", "@me", "guilds", guild, rest @ ..] => {
            let view = find_guild(views, ids, guild)?;
            match (method, rest) {
                ("DELETE", []) => Some(Plan::Leave {
                    server_id: view.server_id().to_owned(),
                }),
                ("PATCH", ["settings"]) => Some(Plan::NotificationSettings {
                    server_id: view.server_id().to_owned(),
                    body: request.body.clone(),
                }),
                ("POST", ["messages", "bulk-delete-mine"]) => missing("deleting all your messages"),
                _ => None,
            }
        }
        ["users", "@me", "guild-visits", ..] => missing("community visits"),
        ["discovery", ..] => missing("a public community directory"),
        _ => None,
    }
}

fn guild_route(
    request: &Request,
    ids: &mut dyn Ids,
    view: &CommunityView,
    rest: &[&str],
) -> Option<Plan> {
    let caps = Capabilities::of(view.bootstrap);
    let body = &request.body;
    match (request.method.as_str(), rest) {
        ("GET", []) => {
            let mut properties = model::properties(ids, view, &caps);
            properties["roles"] = json!(model::roles(ids, view, &caps));
            answer(Response::ok(properties))
        }
        ("PATCH", []) => update_guild(ids, view, body),
        ("POST", ["delete"]) => forbidden(
            "RELAY_HOSTING",
            "A Relay community is deleted by its host, on the hosting page",
        ),
        ("POST", ["transfer-ownership"]) => {
            let Some(user) = body["new_owner_id"].as_str().and_then(|id| view.relay_user(ids, id)) else {
                return bad("Choose a member of this community");
            };
            one(
                view,
                Method::Post,
                "/api/community/owner".into(),
                json!({"user_id": user}),
                Reply::Guild,
            )
        }
        // Relay's own: the page names the friend's conversation, and the link
        // is made and sent on the Rust side.
        ("POST", ["relay-invite"]) => match body["channel_id"].as_str() {
            Some(to) if ids.relay_id(Kind::DmChannel, to).is_some() => Some(Plan::SendInvite {
                server_id: view.server_id().to_owned(),
                to: to.to_owned(),
            }),
            _ => bad("Choose a direct conversation"),
        },
        (_, ["vanity-url"]) => missing("vanity links"),
        (_, ["discovery"]) => missing("a public community directory"),
        (_, ["self-assignable-roles"]) => missing("self-assignable roles"),
        (_, ["roles", "hoist-positions"]) => missing("hoisted roles"),
        (_, ["emojis", "clone"]) | (_, ["stickers", "clone"]) => missing("copying expressions"),
        (_, ["voice-states", ..]) => None,
        ("POST", ["channels"]) => create_channel(ids, view, body),
        ("PATCH", ["channels"]) => move_channels(ids, view, body),
        ("GET", ["members", user]) => {
            let relay = view.relay_user(ids, user)?;
            let member = view.member(&relay)?;
            answer(Response::ok(model::member(ids, view, member)))
        }
        ("PATCH", ["members", "@me"]) => match (body.get("mention_flags"), body.as_object()) {
            (Some(flags), Some(fields)) if fields.len() == 1 => {
                match crate::people::local::mention_flags(flags) {
                    Some(flags) => Some(Plan::ReplyMention {
                        server_id: view.server_id().to_owned(),
                        flags,
                    }),
                    None => bad("mention_flags must be 0, 1 or 2"),
                }
            }
            _ => missing("a separate profile in each community"),
        },
        ("PATCH", ["members", user]) => update_member(ids, view, user, body),
        ("DELETE", ["members", user]) => {
            let relay = view.relay_user(ids, user)?;
            one(
                view,
                Method::Patch,
                format!("/api/members/{relay}"),
                json!({"status": "removed"}),
                Reply::NoContent,
            )
        }
        ("PUT", ["members", user, "roles", role]) => member_role(ids, view, user, role, true),
        ("DELETE", ["members", user, "roles", role]) => member_role(ids, view, user, role, false),
        ("GET", ["bans"]) => calls(
            view,
            vec![
                RelayCall::new(Method::Get, "/api/members", Value::Null),
                RelayCall::new(Method::Get, "/api/audit-log", Value::Null),
            ],
            Reply::Bans,
        ),
        ("PUT", ["bans", user]) => set_status(ids, view, user, "banned"),
        ("DELETE", ["bans", user]) => set_status(ids, view, user, "active"),
        ("POST", ["roles"]) => create_role(view, body),
        ("PATCH", ["roles"]) => order_roles(ids, view, body),
        ("PATCH", ["roles", role]) => update_role(ids, view, role, body),
        ("DELETE", ["roles", role]) => match view.role(ids, role) {
            Some(RoleRef::Custom(id)) => one(
                view,
                Method::Delete,
                format!("/api/roles/{id}"),
                Value::Null,
                Reply::NoContent,
            ),
            Some(_) => built_in_role(),
            None => answer(Response::error(404, "UNKNOWN_ROLE", "Unknown role")),
        },
        ("GET", ["audit-logs"]) => one(
            view,
            Method::Get,
            "/api/audit-log".into(),
            Value::Null,
            Reply::AuditLog(AuditQuery {
                user_id: request.query_value("user_id").map(str::to_owned),
                action_type: request
                    .query_value("action_type")
                    .and_then(|a| a.parse().ok()),
                before: request.query_value("before").map(str::to_owned),
                limit: request.query_value("limit").and_then(|l| l.parse().ok()),
            }),
        ),
        ("GET", ["invites"]) => one(
            view,
            Method::Get,
            "/api/invites".into(),
            Value::Null,
            Reply::Invites,
        ),
        // Relay-only: the moderators' report queue (Reports tab).
        ("GET", ["relay-reports"]) => one(
            view,
            Method::Get,
            "/api/reports".into(),
            Value::Null,
            Reply::Reports,
        ),
        ("POST", ["relay-reports", id, "resolve"]) => {
            if id.is_empty()
                || id.len() > 64
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            {
                return bad("Unknown report");
            }
            one(
                view,
                Method::Put,
                format!("/api/reports/{id}"),
                Value::Null,
                Reply::NoContent,
            )
        }
        ("GET", ["webhooks"]) => {
            if !caps.webhooks {
                return answer(Response::ok(json!([])));
            }
            one(
                view,
                Method::Get,
                "/api/webhooks".into(),
                Value::Null,
                Reply::Webhooks { channel: None },
            )
        }
        ("GET", ["emojis"]) => answer(Response::ok(json!(model::emojis(ids, view)))),
        ("GET", ["stickers"]) => answer(Response::ok(json!(model::stickers(ids, view)))),
        ("POST", ["emojis", "bulk"]) => upload_emojis(view, body),
        ("POST", ["emojis"]) => upload_one(view, "emoji", body),
        ("POST", ["stickers"]) => upload_one(view, "sticker", body),
        ("PATCH", ["emojis", id]) => rename_expression(ids, view, "emoji", id, body),
        ("PATCH", ["stickers", id]) => rename_expression(ids, view, "sticker", id, body),
        ("DELETE", ["emojis", id]) => delete_expression(ids, view, "emoji", id),
        ("DELETE", ["stickers", id]) => delete_expression(ids, view, "sticker", id),
        ("POST", ["members-search"]) => search_members(ids, view, body),
        _ => missing("this community setting"),
    }
}

fn update_guild(ids: &mut dyn Ids, view: &CommunityView, body: &Value) -> Option<Plan> {
    let mut list = Vec::new();
    let current = &view.bootstrap.server_presentation;
    let mut presentation = serde_json::to_value(current).ok()?;
    if presentation["name"]
        .as_str()
        .is_none_or(|n| n.trim().is_empty())
    {
        presentation["name"] = json!(view.bootstrap.server_name);
    }
    let mut changed = false;
    if let Some(name) = body["name"].as_str() {
        presentation["name"] = json!(name);
        changed = true;
    }
    for (fluxer, relay) in [
        ("system_channel_id", "system_channel_id"),
        ("rules_channel_id", "welcome_channel_id"),
    ] {
        match body.get(fluxer) {
            Some(Value::Null) => {
                presentation[relay] = json!("");
                changed = true;
            }
            Some(Value::String(id)) => {
                let relay_id = view.relay_channel(ids, id)?;
                presentation[relay] = json!(relay_id);
                changed = true;
            }
            _ => {}
        }
    }
    if changed {
        list.push(RelayCall::new(
            Method::Patch,
            "/api/server-settings",
            presentation,
        ));
    }
    for (field, kind) in [("icon", "server_icon"), ("banner", "server_banner")] {
        match body.get(field) {
            Some(Value::Null) => list.push(RelayCall::new(
                Method::Delete,
                format!("/api/assets/{kind}/community"),
                Value::Null,
            )),
            Some(Value::String(data)) => list.push(RelayCall::new(
                Method::Put,
                format!("/api/assets/{kind}/community"),
                json!({"image_base64": base64_payload(data)}),
            )),
            _ => {}
        }
    }
    calls(view, list, Reply::Guild)
}

/// Fluxer's overwrites at creation: an `@everyone` deny of VIEW_CHANNEL makes
/// the channel private; anything else becomes Relay channel rules.
fn creation_rules(ids: &mut dyn Ids, view: &CommunityView, body: &Value) -> (bool, Vec<Value>) {
    let mut private = false;
    let mut rules = Vec::new();
    let everyone = view.guild_id(ids);
    for overwrite in body["permission_overwrites"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let id = overwrite["id"].as_str().unwrap_or_default();
        let allow = perms::parse(&overwrite["allow"]);
        let deny = perms::parse(&overwrite["deny"]);
        if id == everyone && allow == 0 && deny & fluxer::VIEW_CHANNEL != 0 {
            private = true;
            continue;
        }
        if let Some(rule) = rule_entry(
            ids,
            view,
            id,
            overwrite["type"].as_u64().unwrap_or(0),
            allow,
        ) {
            rules.push(rule);
        }
    }
    (private, rules)
}

fn rule_entry(
    ids: &mut dyn Ids,
    view: &CommunityView,
    id: &str,
    kind: u64,
    allow: u64,
) -> Option<Value> {
    let bits = perms::collapse(allow);
    let (subject_kind, subject_id) = if kind == 1 {
        ("user", view.relay_user(ids, id)?)
    } else {
        ("role", view.role(ids, id)?.rule_subject().to_owned())
    };
    Some(json!({
        "subject_kind": subject_kind,
        "subject_id": subject_id,
        "read": bits & PERMISSION_READ != 0,
        "send": bits & PERMISSION_SEND != 0,
        "join": bits & PERMISSION_JOIN != 0,
        "stream": bits & PERMISSION_STREAM != 0,
    }))
}

fn create_channel(ids: &mut dyn Ids, view: &CommunityView, body: &Value) -> Option<Plan> {
    let kind = body["type"].as_u64().unwrap_or(0) as u8;
    let name = body["name"].as_str().unwrap_or_default().trim().to_owned();
    if name.is_empty() {
        return bad("Give the channel a name");
    }
    let category = match body["parent_id"].as_str() {
        Some(parent) => Some(view.relay_channel(ids, parent)?),
        None => None,
    };
    let (private, rules) = creation_rules(ids, view, body);
    match kind {
        channel_type::GUILD_CATEGORY => one(
            view,
            Method::Post,
            "/api/categories".into(),
            json!({"name": name, "position": body["position"].as_i64().unwrap_or(0)}),
            Reply::Channel { kind },
        ),
        channel_type::GUILD_TEXT | channel_type::GUILD_VOICE => {
            let mut create = json!({
                "name": name,
                "kind": if kind == channel_type::GUILD_VOICE { "voice" } else { "text" },
                "topic": body["topic"].as_str().unwrap_or_default(),
                "visibility": if private { "private" } else { "public" },
                "category_id": category,
                "position": body["position"].as_i64().unwrap_or(0),
            });
            if kind == channel_type::GUILD_TEXT {
                create["slowmode_seconds"] =
                    json!(body["rate_limit_per_user"].as_u64().unwrap_or(0));
            }
            // Rules need the new id: the wiring sends them after the create
            // (`follow_up_rules`), since a plan's paths are fixed in advance.
            let mut plan = one(
                view,
                Method::Post,
                "/api/channels".into(),
                create,
                Reply::Channel { kind },
            )?;
            if !rules.is_empty() {
                if let Plan::Calls { calls, .. } = &mut plan {
                    calls.push(RelayCall::new(
                        Method::Put,
                        format!("{FOLLOW_UP}/permissions"),
                        json!({"entries": rules}),
                    ));
                }
            }
            Some(plan)
        }
        channel_type::GUILD_FORUM
        | channel_type::GUILD_ANNOUNCEMENT
        | channel_type::GUILD_STAGE_VOICE => {
            let relay_kind = match kind {
                channel_type::GUILD_FORUM => "forum",
                channel_type::GUILD_ANNOUNCEMENT => "announcement",
                _ => "stage",
            };
            let mut list = vec![RelayCall::new(
                Method::Post,
                "/api/conversations",
                json!({"name": name, "kind": relay_kind}),
            )];
            let mut edit = json!({});
            if let Some(category) = category {
                edit["category_id"] = json!(category);
            }
            if let Some(topic) = body["topic"].as_str().filter(|t| !t.is_empty()) {
                edit["topic"] = json!(topic);
            }
            if private {
                edit["visibility"] = json!("private");
            }
            if edit.as_object().is_some_and(|o| !o.is_empty()) {
                list.push(RelayCall::new(Method::Patch, FOLLOW_UP, edit));
            }
            if !rules.is_empty() {
                list.push(RelayCall::new(
                    Method::Put,
                    format!("{FOLLOW_UP}/permissions"),
                    json!({"entries": rules}),
                ));
            }
            calls(view, list, Reply::Channel { kind })
        }
        _ => missing("this channel type"),
    }
}

/// Placeholder path for calls on a channel the first call of the plan
/// creates: the wiring replaces it with `/api/channels/<new id>`.
pub const FOLLOW_UP: &str = "/api/channels/{created}";

/// Fill `FOLLOW_UP` in a later call with the id the first call returned.
pub fn follow_up_path(path: &str, first_result: &Value) -> Option<String> {
    if !path.starts_with(FOLLOW_UP) {
        return Some(path.to_owned());
    }
    let id = first_result["id"]
        .as_str()
        .or_else(|| first_result["channel_id"].as_str())?;
    Some(path.replacen("{created}", id, 1))
}

/// A list Relay keeps an order of: all categories, or the channels of one
/// kind in one category (or outside every category).
#[derive(Clone, PartialEq, Eq)]
enum OrderedList {
    Categories,
    Channels {
        kind: String,
        category: Option<String>,
    },
}

/// One row of the window's channel list: a category, or a channel of the
/// guild's own list.
struct ListedChannel {
    relay_id: String,
    fluxer_id: String,
    list: OrderedList,
    position: i64,
}

impl ListedChannel {
    /// The category it is shown in; categories themselves are in none.
    fn category(&self) -> Option<&str> {
        match &self.list {
            OrderedList::Categories => None,
            OrderedList::Channels { category, .. } => category.as_deref(),
        }
    }
}

/// Every row in the order the window sorts by: position, then id
/// (`compareChannelOrdering`), and inside a category text before voice.
fn listed_channels(ids: &mut dyn Ids, view: &CommunityView) -> Vec<ListedChannel> {
    let mut rows: Vec<ListedChannel> = Vec::new();
    for category in view.categories {
        rows.push(ListedChannel {
            relay_id: category.id.clone(),
            fluxer_id: view.channel_id(ids, &category.id),
            list: OrderedList::Categories,
            position: category.position,
        });
    }
    for channel in &view.bootstrap.channels {
        if model::type_of(view, channel).is_none() {
            continue;
        }
        rows.push(ListedChannel {
            relay_id: channel.id.clone(),
            fluxer_id: view.channel_id(ids, &channel.id),
            list: OrderedList::Channels {
                kind: channel.kind.clone(),
                category: channel.category_id.clone(),
            },
            position: channel.position,
        });
    }
    rows.sort_by_cached_key(|row| {
        let voice = matches!(&row.list, OrderedList::Channels { kind, category: Some(_) } if kind == "voice");
        (
            voice,
            row.position,
            row.fluxer_id.parse::<u64>().unwrap_or(u64::MAX),
        )
    });
    rows
}

/// `PATCH /guilds/{id}/channels`. The window sends the one row that was
/// dragged, with its new category and the row now above it
/// (`preceding_sibling_id`, `null` for the top). Relay moves a row before
/// another one of the same list.
fn move_channels(ids: &mut dyn Ids, view: &CommunityView, body: &Value) -> Option<Plan> {
    let Some(moves) = body.as_array() else {
        return bad("Send a list of channel positions");
    };
    if view.categories.is_empty() && !moves.is_empty() {
        // Without the category list a category cannot be told from a channel.
        let named = moves.iter().any(|m| {
            m["id"]
                .as_str()
                .and_then(|id| view.relay_channel(ids, id))
                .is_some_and(|id| !view.bootstrap.channels.iter().any(|c| c.id == id))
        });
        if named {
            return Some(Plan::Fetch {
                server_id: view.server_id().to_owned(),
                what: Fetch::Categories,
            });
        }
    }
    let rows = listed_channels(ids, view);
    let mut ordered = Vec::new();
    for item in moves {
        let Some(row) = item["id"]
            .as_str()
            .and_then(|id| rows.iter().find(|row| row.fluxer_id == id))
        else {
            continue;
        };
        let list = match (&row.list, item.get("parent_id")) {
            (OrderedList::Channels { kind, .. }, Some(parent)) => {
                let category = match parent.as_str() {
                    None => None,
                    Some(parent) => match rows
                        .iter()
                        .find(|r| r.fluxer_id == parent && r.list == OrderedList::Categories)
                    {
                        Some(category) => Some(category.relay_id.clone()),
                        None => return bad("Unknown category"),
                    },
                };
                OrderedList::Channels {
                    kind: kind.clone(),
                    category,
                }
            }
            (list, _) => list.clone(),
        };
        let position = item["position"].as_i64().unwrap_or(i64::MAX);
        ordered.push((row, list, item.get("preceding_sibling_id"), position));
    }
    ordered.sort_by_key(|(.., position)| *position);
    // Without the row above, the items are the new order of their lists: walk
    // it back to front so each is placed before the one that follows it.
    let mut placed: Vec<(OrderedList, String)> = Vec::new();
    let mut list = Vec::new();
    for (row, target, above, _) in ordered.into_iter().rev() {
        let before = match above {
            Some(above) => {
                let shown_in = match &target {
                    OrderedList::Categories => None,
                    OrderedList::Channels { category, .. } => category.as_deref(),
                };
                let siblings: Vec<&ListedChannel> = rows
                    .iter()
                    .filter(|r| r.relay_id != row.relay_id && r.category() == shown_in)
                    .collect();
                // The row above can be of another list, such as the last text
                // channel over the first voice channel.
                let from = match above.as_str() {
                    None => 0,
                    Some(above) => match siblings.iter().position(|r| r.fluxer_id == above) {
                        Some(index) => index + 1,
                        None => return bad("The channel above is not in that category"),
                    },
                };
                siblings[from..]
                    .iter()
                    .find(|r| r.list == target)
                    .map(|r| r.relay_id.clone())
            }
            None => placed
                .iter()
                .rev()
                .find(|(list, _)| *list == target)
                .map(|(_, id)| id.clone()),
        };
        let id = &row.relay_id;
        list.push(match &target {
            OrderedList::Categories => RelayCall::new(
                Method::Put,
                format!("/api/categories/{id}/move"),
                json!({"before_id": before}),
            ),
            // Always name the category: leaving it out means "none".
            OrderedList::Channels { category, .. } => RelayCall::new(
                Method::Put,
                format!("/api/channels/{id}/move"),
                json!({"before_id": before, "category_id": category}),
            ),
        });
        placed.push((target, id.clone()));
    }
    calls(view, list, Reply::NoContent)
}

fn update_member(
    ids: &mut dyn Ids,
    view: &CommunityView,
    user: &str,
    body: &Value,
) -> Option<Plan> {
    let relay = view.relay_user(ids, user)?;
    let target = view.member(&relay)?.clone();
    let mut list = Vec::new();
    let mut reply_roles = None;
    let mut reply_timeout = None;
    if let Some(wanted) = body.get("roles").and_then(Value::as_array) {
        let wanted: Vec<String> = wanted
            .iter()
            .filter_map(|r| r.as_str().map(str::to_owned))
            .collect();
        let mut custom = Vec::new();
        let mut base = "member";
        for role in &wanted {
            match view.role(ids, role) {
                Some(RoleRef::Admin) => base = "admin",
                Some(RoleRef::Moderator) if base != "admin" => base = "moderator",
                Some(RoleRef::Custom(id)) => custom.push(id),
                _ => {}
            }
        }
        if base != target.role {
            list.push(RelayCall::new(
                Method::Patch,
                format!("/api/members/{relay}"),
                json!({"role": base}),
            ));
        }
        let current: Vec<String> = view
            .bootstrap
            .member_roles
            .iter()
            .find(|m| m.user_id == relay)
            .map(|m| m.role_ids.clone())
            .unwrap_or_default();
        let mut sorted_custom = custom.clone();
        sorted_custom.sort();
        let mut sorted_current = current.clone();
        sorted_current.sort();
        if sorted_custom != sorted_current {
            list.push(RelayCall::new(
                Method::Put,
                format!("/api/members/{relay}/roles"),
                json!({"user_id": relay, "role_ids": custom}),
            ));
        }
        reply_roles = Some(wanted);
    }
    match body.get("communication_disabled_until") {
        Some(Value::Null) => {
            list.push(RelayCall::new(
                Method::Delete,
                format!("/api/members/{relay}/timeout"),
                Value::Null,
            ));
            reply_timeout = Some(None);
        }
        Some(Value::String(until)) => {
            let Some(until_ms) = parse_iso_ms(until) else {
                return bad("Unreadable timeout end");
            };
            let minutes = until_ms.saturating_sub(view.now_ms).div_ceil(60_000).max(1);
            if minutes > MAX_TIMEOUT_MINUTES {
                return bad("A timeout can last up to 28 days");
            }
            let reason = body["timeout_reason"].as_str().unwrap_or_default();
            list.push(RelayCall::new(
                Method::Put,
                format!("/api/members/{relay}/timeout"),
                json!({"minutes": minutes, "reason": reason.chars().take(500).collect::<String>()}),
            ));
            reply_timeout = Some(Some(model::iso_ms(view.now_ms + minutes * 60_000)));
        }
        _ => {}
    }
    if list.is_empty()
        && body
            .as_object()
            .is_some_and(|o| o.keys().any(|k| k != "roles"))
    {
        return missing("changing this member setting");
    }
    calls(
        view,
        list,
        Reply::Member {
            user: relay,
            roles: reply_roles,
            timeout_until: reply_timeout,
        },
    )
}

/// Relay's longest timeout (`relay-server/src/timeouts.rs`).
pub const MAX_TIMEOUT_MINUTES: u64 = 28 * 24 * 60;

fn member_role(
    ids: &mut dyn Ids,
    view: &CommunityView,
    user: &str,
    role: &str,
    add: bool,
) -> Option<Plan> {
    let relay = view.relay_user(ids, user)?;
    let target = view.member(&relay)?.clone();
    match view.role(ids, role)? {
        RoleRef::Everyone => built_in_role(),
        builtin @ (RoleRef::Admin | RoleRef::Moderator) if !add => {
            if target.role != builtin.rule_subject() {
                return answer(Response::no_content());
            }
            one(
                view,
                Method::Patch,
                format!("/api/members/{relay}"),
                json!({"role": "member"}),
                Reply::NoContent,
            )
        }
        builtin @ (RoleRef::Admin | RoleRef::Moderator) => {
            let base = builtin.rule_subject().to_owned();
            if target.role == "admin" && base == "moderator" {
                // Admin already includes everything a moderator can do.
                return answer(Response::no_content());
            }
            one(
                view,
                Method::Patch,
                format!("/api/members/{relay}"),
                json!({"role": base}),
                Reply::NoContent,
            )
        }
        RoleRef::Custom(id) => {
            let mut current: Vec<String> = view
                .bootstrap
                .member_roles
                .iter()
                .find(|m| m.user_id == relay)
                .map(|m| m.role_ids.clone())
                .unwrap_or_default();
            let had = current.contains(&id);
            if had == add {
                return answer(Response::no_content());
            }
            if add {
                current.push(id);
            } else {
                current.retain(|r| *r != id);
            }
            one(
                view,
                Method::Put,
                format!("/api/members/{relay}/roles"),
                json!({"user_id": relay, "role_ids": current}),
                Reply::NoContent,
            )
        }
    }
}

fn set_status(ids: &mut dyn Ids, view: &CommunityView, user: &str, status: &str) -> Option<Plan> {
    // Banned people are not in the bootstrap, so the id is looked up directly.
    let relay = view.relay_user(ids, user)?;
    one(
        view,
        Method::Patch,
        format!("/api/members/{relay}"),
        json!({"status": status}),
        Reply::NoContent,
    )
}

fn built_in_role() -> Option<Plan> {
    forbidden(
        "RELAY_BUILT_IN_ROLE",
        "Relay's built-in roles cannot be changed. Give people the role instead.",
    )
}

fn create_role(view: &CommunityView, body: &Value) -> Option<Plan> {
    let name = body["name"].as_str().unwrap_or("new role").trim();
    let top = view
        .bootstrap
        .roles
        .iter()
        .map(|r| r.position)
        .max()
        .unwrap_or(0);
    if top >= 1000 {
        return bad("This community has no free role position left");
    }
    let role = json!({
        "name": if name.is_empty() { "new role" } else { name },
        "color": body["color"].as_u64().unwrap_or(0).min(0xff_ffff),
        "position": top + 1,
        "permissions": perms::collapse(perms::parse(&body["permissions"])),
    });
    one(view, Method::Post, "/api/roles".into(), role, Reply::Role)
}

fn update_role(ids: &mut dyn Ids, view: &CommunityView, role: &str, body: &Value) -> Option<Plan> {
    let id = match view.role(ids, role) {
        Some(RoleRef::Custom(id)) => id,
        Some(_) => return built_in_role(),
        None => return answer(Response::error(404, "UNKNOWN_ROLE", "Unknown role")),
    };
    let current = view.bootstrap.roles.iter().find(|r| r.id == id)?;
    let mut role: CommunityRole = current.clone();
    if let Some(name) = body["name"].as_str() {
        role.name = name.trim().to_owned();
    }
    if let Some(color) = body["color"].as_u64() {
        role.color = color.min(0xff_ffff) as u32;
    }
    if body.get("permissions").is_some() {
        role.permissions = perms::collapse(perms::parse(&body["permissions"]));
    }
    one(
        view,
        Method::Put,
        format!("/api/roles/{id}"),
        serde_json::to_value(role).ok()?,
        Reply::Role,
    )
}

fn order_roles(ids: &mut dyn Ids, view: &CommunityView, body: &Value) -> Option<Plan> {
    let Some(items) = body.as_array() else {
        return bad("Send a list of role positions");
    };
    let mut custom: Vec<(i64, CommunityRole)> = Vec::new();
    for item in items {
        let Some(RoleRef::Custom(id)) = item["id"].as_str().and_then(|r| view.role(ids, r)) else {
            continue;
        };
        let Some(role) = view.bootstrap.roles.iter().find(|r| r.id == id) else {
            continue;
        };
        custom.push((item["position"].as_i64().unwrap_or(0), role.clone()));
    }
    custom.sort_by_key(|(position, role)| (*position, role.position));
    let mut list = Vec::new();
    for (index, (_, mut role)) in custom.into_iter().enumerate() {
        let position = index as u32 + 1;
        if role.position != position {
            role.position = position;
            list.push(RelayCall::new(
                Method::Put,
                format!("/api/roles/{}", role.id),
                serde_json::to_value(role).ok()?,
            ));
        }
    }
    calls(view, list, Reply::NoContent)
}

fn upload_one(view: &CommunityView, kind: &'static str, body: &Value) -> Option<Plan> {
    let name = body["name"].as_str().unwrap_or_default();
    let image = body["image"].as_str().unwrap_or_default();
    if !valid_expression_name(kind, name) || image.is_empty() {
        return bad("Use a name of 2 to 32 letters, digits or _ and an image");
    }
    one(
        view,
        Method::Put,
        format!("/api/assets/{kind}/{name}"),
        json!({"image_base64": base64_payload(image)}),
        Reply::Expression { kind },
    )
}

fn upload_emojis(view: &CommunityView, body: &Value) -> Option<Plan> {
    let mut list = Vec::new();
    let mut names = Vec::new();
    for item in body["emojis"].as_array().into_iter().flatten() {
        let name = item["name"].as_str().unwrap_or_default();
        let image = item["image"].as_str().unwrap_or_default();
        if !valid_expression_name("emoji", name) || image.is_empty() {
            continue;
        }
        names.push(name.to_owned());
        list.push(RelayCall::new(
            Method::Put,
            format!("/api/assets/emoji/{name}"),
            json!({"image_base64": base64_payload(image)}),
        ));
    }
    Some(Plan::Calls {
        server_id: view.server_id().to_owned(),
        calls: list,
        mode: Mode::Each,
        reply: Reply::EmojiBulk { names },
    })
}

/// Relay's rule (`relay-server/src/assets.rs`): 2 to 32 of `A-Za-z0-9_`.
pub fn valid_expression_name(_kind: &str, name: &str) -> bool {
    (2..=32).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn rename_expression(
    ids: &mut dyn Ids,
    view: &CommunityView,
    kind: &'static str,
    id: &str,
    body: &Value,
) -> Option<Plan> {
    let Some(asset) = model::asset_by_snowflake(ids, view, kind, id) else {
        return answer(Response::error(
            404,
            "UNKNOWN_EMOJI",
            "Unknown emoji or sticker",
        ));
    };
    let Some(name) = body["name"].as_str() else {
        return missing("changing this emoji or sticker detail");
    };
    if name == asset.name {
        return answer(Response::ok(
            json!({"id": id, "name": name, "animated": false, "nsfw": false}),
        ));
    }
    if !valid_expression_name(kind, name) {
        return bad("Use a name of 2 to 32 letters, digits or _");
    }
    // Relay renames in place (same id and image), so the snowflake stays.
    one(
        view,
        Method::Patch,
        format!("/api/assets/{kind}/{}", asset.name),
        json!({"name": name}),
        Reply::Expression { kind },
    )
}

fn delete_expression(
    ids: &mut dyn Ids,
    view: &CommunityView,
    kind: &str,
    id: &str,
) -> Option<Plan> {
    let Some(asset) = model::asset_by_snowflake(ids, view, kind, id) else {
        return answer(Response::error(
            404,
            "UNKNOWN_EMOJI",
            "Unknown emoji or sticker",
        ));
    };
    one(
        view,
        Method::Delete,
        format!("/api/assets/{kind}/{}", asset.name),
        Value::Null,
        Reply::NoContent,
    )
}

/// Fluxer's member search (Members tab), answered locally.
/// The rows of the Members page: everybody by name, one page at a time. Relay
/// does not know when or how somebody joined, so the page does not ask.
fn search_members(ids: &mut dyn Ids, view: &CommunityView, body: &Value) -> Option<Plan> {
    let query = body["query"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let limit = body["limit"].as_u64().unwrap_or(25).clamp(1, 1000) as usize;
    let offset = body["offset"].as_u64().unwrap_or(0) as usize;
    let wanted: Vec<&str> = body["role_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let shown = |user: &User| match user.profile.display_name.trim() {
        "" => user.username.clone(),
        name => name.to_owned(),
    };
    let mut users: Vec<&User> = view
        .bootstrap
        .members
        .iter()
        .filter(|user| {
            user.username.to_lowercase().contains(&query)
                || shown(user).to_lowercase().contains(&query)
        })
        .collect();
    users.sort_by_cached_key(|user| (shown(user).to_lowercase(), user.id.clone()));
    let guild = view.guild_id(ids);
    let rows: Vec<Value> = users
        .into_iter()
        .filter_map(|user| {
            let member = model::member(ids, view, user);
            let roles = member["roles"].as_array().cloned().unwrap_or_default();
            if !wanted
                .iter()
                .all(|id| roles.iter().any(|role| role.as_str() == Some(id)))
            {
                return None;
            }
            let id = member["user"]["id"].as_str().unwrap_or_default().to_owned();
            Some(json!({
                "id": format!("{guild}:{id}"),
                "guild_id": guild,
                "user_id": id,
                "username": member["user"]["username"],
                "discriminator": member["user"]["discriminator"],
                "global_name": member["user"]["global_name"],
                "nickname": member["nick"],
                "role_ids": roles,
                "joined_at": 0,
                "supplemental": {
                    "join_source_type": null,
                    "source_invite_code": null,
                    "inviter_id": null,
                },
                "is_bot": false,
            }))
        })
        .collect();
    let total = rows.len();
    let page: Vec<Value> = rows.into_iter().skip(offset).take(limit).collect();
    answer(Response::ok(json!({
        "guild_id": guild,
        "page_result_count": page.len(),
        "total_result_count": total,
        "members": page,
        "indexing": false,
    })))
}

fn channel_route(
    request: &Request,
    ids: &mut dyn Ids,
    view: &CommunityView,
    relay_id: &str,
    rest: &[&str],
) -> Option<Plan> {
    let caps = Capabilities::of(view.bootstrap);
    let is_category = view.category(relay_id).is_some();
    let channel = view.bootstrap.channels.iter().find(|c| c.id == relay_id);
    let guild_channel = channel.is_some_and(|c| model::type_of(view, c).is_some());
    if !is_category && !guild_channel {
        if channel.is_none() && view.categories.is_empty() && view.has(PERMISSION_CHANNELS) {
            return Some(Plan::Fetch {
                server_id: view.server_id().to_owned(),
                what: Fetch::Categories,
            });
        }
        // Threads, groups and messages belong to other areas.
        return None;
    }
    let body = &request.body;
    match (request.method.as_str(), rest) {
        ("PATCH", []) if is_category => {
            let mut edit = json!({});
            if let Some(name) = body["name"].as_str() {
                edit["name"] = json!(name);
            }
            if let Some(position) = body["position"].as_i64() {
                edit["position"] = json!(position);
            }
            one(view, Method::Patch, format!("/api/categories/{relay_id}"), edit, Reply::Channel { kind: channel_type::GUILD_CATEGORY })
        }
        ("PATCH", []) => {
            let channel = channel?;
            let kind = model::type_of(view, channel)?;
            let mut edit = json!({});
            if let Some(name) = body["name"].as_str() {
                edit["name"] = json!(name);
            }
            match body.get("topic") {
                Some(Value::Null) => edit["topic"] = json!(""),
                Some(Value::String(topic)) => edit["topic"] = json!(topic),
                _ => {}
            }
            match body.get("parent_id") {
                Some(Value::Null) => edit["category_id"] = json!(""),
                Some(Value::String(parent)) => edit["category_id"] = json!(view.relay_channel(ids, parent)?),
                _ => {}
            }
            if let Some(position) = body["position"].as_i64() {
                edit["position"] = json!(position);
            }
            if let Some(seconds) = body["rate_limit_per_user"].as_u64() {
                if kind != channel_type::GUILD_TEXT && seconds > 0 {
                    return bad("Slow mode works in text channels");
                }
                edit["slowmode_seconds"] = json!(seconds);
            }
            if edit.as_object().is_some_and(|o| o.is_empty()) {
                if body.as_object().is_some_and(|o| !o.is_empty()) {
                    return missing("changing this channel setting");
                }
                return answer(Response::ok(model::channel(ids, view, &caps, channel)?));
            }
            one(view, Method::Patch, format!("/api/channels/{relay_id}"), edit, Reply::Channel { kind })
        }
        ("DELETE", []) if is_category => one(view, Method::Delete, format!("/api/categories/{relay_id}"), Value::Null, Reply::NoContent),
        ("DELETE", []) => one(view, Method::Delete, format!("/api/channels/{relay_id}"), Value::Null, Reply::NoContent),
        ("PATCH", ["slowmode"]) => one(
            view,
            Method::Patch,
            format!("/api/channels/{relay_id}"),
            json!({"slowmode_seconds": body["rate_limit_per_user"].as_u64().unwrap_or(0)}),
            Reply::NoContent,
        ),
        ("GET", ["rtc-regions"]) => answer(Response::ok(json!([]))),
        (method @ ("PUT" | "DELETE"), ["permissions", target]) if !is_category => {
            overwrite(ids, view, relay_id, target, method == "DELETE", body)
        }
        (_, ["permissions", _]) => missing("permissions on a category"),
        ("POST", ["invites"]) => match invite_limits(&caps, body) {
            Ok(limits) => Some(Plan::CreateInvite {
                server_id: view.server_id().to_owned(),
                channel_id: relay_id.to_owned(),
                limits,
            }),
            Err(message) => bad(message),
        },
        ("GET", ["invites"]) => one(view, Method::Get, "/api/invites".into(), Value::Null, Reply::Invites),
        ("GET", ["webhooks"]) if caps.webhooks => one(
            view,
            Method::Get,
            "/api/webhooks".into(),
            Value::Null,
            Reply::Webhooks { channel: Some(relay_id.to_owned()) },
        ),
        ("GET", ["webhooks"]) => answer(Response::ok(json!([]))),
        ("POST", ["webhooks"]) if caps.webhooks => {
            let name = body["name"].as_str().unwrap_or_default().trim();
            if name.is_empty() || name.chars().count() > 80 {
                return bad("Name the webhook with 1 to 80 characters");
            }
            one(
                view,
                Method::Post,
                "/api/webhooks".into(),
                json!({"name": name, "channel_id": relay_id}),
                Reply::Webhook,
            )
        }
        ("POST", ["webhooks"]) => forbidden(
            "RELAY_ENCRYPTED_COMMUNITY",
            "Webhooks work only in open communities, because the host must be able to read their messages",
        ),
        (_, ["followers"]) | (_, ["follower-stats"]) => missing("following announcement channels"),
        _ => None,
    }
}

fn overwrite(
    ids: &mut dyn Ids,
    view: &CommunityView,
    channel: &str,
    target: &str,
    remove: bool,
    body: &Value,
) -> Option<Plan> {
    let Some(rules) = view.channel_rules.get(channel) else {
        if !view.has(PERMISSION_CHANNELS) {
            return forbidden(
                "MISSING_PERMISSIONS",
                "You cannot change this channel's permissions",
            );
        }
        return Some(Plan::Fetch {
            server_id: view.server_id().to_owned(),
            what: Fetch::ChannelRules(channel.to_owned()),
        });
    };
    let kind = body["type"].as_u64().unwrap_or_else(|| {
        if view.relay_user(ids, target).is_some() {
            1
        } else {
            0
        }
    });
    let (subject_kind, subject_id) = if kind == 1 {
        ("user", view.relay_user(ids, target)?)
    } else {
        ("role", view.role(ids, target)?.rule_subject().to_owned())
    };
    let mut entries: Vec<Value> = rules
        .iter()
        .filter(|r| !(r.subject_kind == subject_kind && r.subject_id == subject_id))
        .filter_map(|r| serde_json::to_value(r).ok())
        .collect();
    if !remove {
        entries.push(rule_entry(
            ids,
            view,
            target,
            kind,
            perms::parse(&body["allow"]),
        )?);
    }
    one(
        view,
        Method::Put,
        format!("/api/channels/{channel}/permissions"),
        json!({"entries": entries}),
        Reply::NoContent,
    )
}

fn invite_route(
    request: &Request,
    ids: &mut dyn Ids,
    views: &[CommunityView],
    handles: &mut Handles,
    code: &str,
) -> Option<Plan> {
    if Handles::is_handle(code) {
        let entry = handles.get(code)?.clone();
        return match request.method.as_str() {
            "GET" => {
                let known = match &entry.origin {
                    Origin::Created { server_id } => {
                        views.iter().find(|v| v.server_id() == server_id).map(|v| {
                            let caps = Capabilities::of(v.bootstrap);
                            (
                                model::properties(ids, v, &caps),
                                model::landing_channel(ids, v, None),
                            )
                        })
                    }
                    Origin::Pasted => None,
                };
                let (guild, channel) = known.unzip();
                answer(Response::ok(handle_invite(code, guild, channel)))
            }
            "POST" => Some(Plan::Join {
                handle: code.to_owned(),
            }),
            "DELETE" => {
                handles.forget(code);
                answer(Response::no_content())
            }
            _ => None,
        };
    }
    if request.method != "DELETE" {
        return answer(Response::error(404, "UNKNOWN_INVITE", "Unknown invitation"));
    }
    // A listed invite: its code is the snowflake of the server's invite id.
    for view in views {
        if let Some(key) = ids.relay_id(Kind::Invite, code) {
            if let Some(hash) = key.strip_prefix(&format!("{}/", view.server_id())) {
                return one(
                    view,
                    Method::Delete,
                    format!("/api/invites/{hash}"),
                    Value::Null,
                    Reply::NoContent,
                );
            }
        }
    }
    answer(Response::error(404, "UNKNOWN_INVITE", "Unknown invitation"))
}

/// The Fluxer invite object for a handle. `guild` is known for invitations
/// made here; a pasted one shows a placeholder until Relay has checked it.
pub fn handle_invite(handle: &str, guild: Option<Value>, channel: Option<Value>) -> Value {
    let guild = guild.unwrap_or_else(
        || json!({"id": "0", "name": "Relay community", "icon": null, "features": []}),
    );
    let encrypted = guild["features"]
        .as_array()
        .is_some_and(|f| f.iter().any(|x| x == super::caps::FEATURE_ENCRYPTED));
    json!({
        "code": handle,
        "type": 0,
        "guild": {"id": guild["id"], "name": guild["name"], "icon": guild["icon"], "features": guild["features"]},
        "channel": channel.unwrap_or_else(model::placeholder_channel),
        "inviter": null,
        "temporary": false,
        "relay": {"verifiable": encrypted},
    })
}

fn webhook_route(
    request: &Request,
    ids: &mut dyn Ids,
    views: &[CommunityView],
    hook: &str,
    rest: &[&str],
) -> Option<Plan> {
    let key = ids.relay_id(Kind::Webhook, hook)?;
    let view = views
        .iter()
        .find(|v| key.starts_with(&format!("{}/", v.server_id())))?;
    let relay = key[view.server_id().len() + 1..].to_owned();
    let body = &request.body;
    match (request.method.as_str(), rest) {
        ("PATCH", []) => {
            let mut edit = json!({});
            if let Some(name) = body["name"].as_str() {
                edit["name"] = json!(name.trim());
            }
            if let Some(channel) = body["channel_id"].as_str() {
                edit["channel_id"] = json!(view.relay_channel(ids, channel)?);
            }
            one(
                view,
                Method::Patch,
                format!("/api/webhooks/{relay}"),
                edit,
                Reply::Webhook,
            )
        }
        ("DELETE", []) => one(
            view,
            Method::Delete,
            format!("/api/webhooks/{relay}"),
            Value::Null,
            Reply::NoContent,
        ),
        // Relay-only: a new secret retires the old address.
        ("POST", ["relay-secret"]) => one(
            view,
            Method::Post,
            format!("/api/webhooks/{relay}/token"),
            Value::Null,
            Reply::Webhook,
        ),
        _ => missing("this webhook action"),
    }
}

fn report_route(
    request: &Request,
    ids: &mut dyn Ids,
    views: &[CommunityView],
    target: &str,
) -> Option<Plan> {
    let body = &request.body;
    if body["revision_hash"] != reports::REVISION {
        return answer(Response::error(
            409,
            "REPORT_FLOW_OUTDATED",
            "Open the report form again",
        ));
    }
    let Some((reason, share)) = reports::answers(body) else {
        return bad("Choose a reason");
    };
    let (view, report) = match target {
        "message" => {
            let channel = body["channel_id"].as_str()?;
            let (view, channel_id) = find_channel(views, ids, channel)?;
            let message = ids.relay_id(Kind::Message, body["message_id"].as_str()?)?;
            let message_id = message
                .strip_prefix(&format!("{}/", view.server_id()))
                .map(str::to_owned)?;
            (
                view,
                Report {
                    reported_user: None,
                    message_id: Some(message_id),
                    channel_id: Some(channel_id),
                    reason,
                    share,
                },
            )
        }
        "user" => {
            let user = body["user_id"].as_str()?;
            let view = match body["guild_id"].as_str() {
                Some(guild) => find_guild(views, ids, guild)?,
                None => views.iter().find(|v| v.relay_user(ids, user).is_some())?,
            };
            (
                view,
                Report {
                    reported_user: Some(view.relay_user(ids, user)?),
                    message_id: None,
                    channel_id: None,
                    reason,
                    share: false,
                },
            )
        }
        _ => return missing("reporting a whole community"),
    };
    Some(Plan::Report {
        server_id: view.server_id().to_owned(),
        report,
    })
}

/// `YYYY-MM-DDTHH:MM:SS[.fff](Z|+00:00)` to milliseconds since 1970.
pub fn parse_iso_ms(text: &str) -> Option<u64> {
    let text = text.trim();
    let (date, time) = text.split_once('T')?;
    let mut date_parts = date.splitn(3, '-').map(|p| p.parse::<i64>());
    let (year, month, day) = (
        date_parts.next()?.ok()?,
        date_parts.next()?.ok()?,
        date_parts.next()?.ok()?,
    );
    let (clock, offset_minutes) = if let Some(clock) = time.strip_suffix('Z') {
        (clock, 0i64)
    } else if let Some(index) = time.rfind(['+', '-']) {
        let (clock, zone) = time.split_at(index);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let (h, m) = zone[1..].split_once(':')?;
        (
            clock,
            sign * (h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?),
        )
    } else {
        (time, 0)
    };
    let (hms, fraction) = clock.split_once('.').unwrap_or((clock, "0"));
    let mut hms_parts = hms.splitn(3, ':').map(|p| p.parse::<i64>());
    let (hour, minute, second) = (
        hms_parts.next()?.ok()?,
        hms_parts.next()?.ok()?,
        hms_parts.next()?.ok()?,
    );
    let millis: i64 = format!("{:0<3}", &fraction[..fraction.len().min(3)])
        .parse()
        .ok()?;
    // days_from_civil (Howard Hinnant).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let total =
        ((days * 24 + hour) * 60 + minute - offset_minutes) * 60_000 + second * 1000 + millis;
    u64::try_from(total).ok()
}

/// Limits from Fluxer's invite window (`max_uses`, `max_age` in seconds).
/// Without either, Relay's default: one use for 24 hours. Only an open
/// community takes others; Relay has no unlimited or never-expiring
/// invitations and no temporary membership.
pub fn invite_limits(
    caps: &Capabilities,
    body: &Value,
) -> Result<Option<(u32, u64)>, &'static str> {
    if body["temporary"].as_bool() == Some(true) {
        return Err("Relay has no temporary membership");
    }
    let uses = body["max_uses"].as_u64();
    let age = body["max_age"].as_u64();
    if uses.is_none() && age.is_none() {
        return Ok(None);
    }
    if caps.encrypted {
        return Err("Invitations to an end-to-end encrypted community work once and for 24 hours");
    }
    let uses = uses.unwrap_or(1);
    let age = age.unwrap_or(86_400);
    if !(1..=1000).contains(&uses) {
        return Err("Choose 1 to 1000 uses");
    }
    if !(60..=30 * 86_400).contains(&age) {
        return Err("Choose a lifetime from 1 minute to 30 days");
    }
    Ok(Some((uses as u32, age)))
}
