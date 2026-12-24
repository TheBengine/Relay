//! Relay's community objects as Fluxer JSON.
use super::caps::Capabilities;
use super::perms::{self, fluxer, RELAY_CHANNEL_BITS};
use super::view::{AdminMember, Category, CommunityView};
use crate::ids::Kind;
use crate::Ids;
use relay_protocol::{
    AuditEntry, Channel, CommunityRole, MediaAsset, User, PERMISSION_ALL, PERMISSION_INVITES,
    PERMISSION_MEMBERS, PERMISSION_MESSAGES,
};
use serde_json::{json, Value};

/// Fluxer channel types (`packages/constants/src/ChannelConstants.ts`).
pub mod channel_type {
    pub const GUILD_TEXT: u8 = 0;
    pub const GUILD_VOICE: u8 = 2;
    pub const GUILD_CATEGORY: u8 = 4;
    pub const GUILD_ANNOUNCEMENT: u8 = 5;
    pub const GUILD_STAGE_VOICE: u8 = 13;
    pub const GUILD_FORUM: u8 = 15;
}

/// Relay's built-in role bits (`relay-server/src/roles.rs`).
pub const MEMBER_BITS: u32 = 15;
pub const MODERATOR_BITS: u32 = 15 | PERMISSION_MESSAGES | PERMISSION_MEMBERS | PERMISSION_INVITES;
pub const ADMIN_BITS: u32 = PERMISSION_ALL;

/// Milliseconds since 1970 as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
pub fn iso_ms(ms: u64) -> String {
    let days = (ms / 86_400_000) as i64;
    let rest = ms % 86_400_000;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

/// Relay keeps no join time; Fluxer requires one. The Unix epoch reads as
/// "unknown" and sorts first.
pub const UNKNOWN_TIME: &str = "1970-01-01T00:00:00.000Z";

/// The admin-relevant part of the guild `properties` object. The foundation
/// builds the rest of the guild; this area owns these fields.
pub fn properties(ids: &mut dyn Ids, view: &CommunityView, caps: &Capabilities) -> Value {
    let b = view.bootstrap;
    let guild = view.guild_id(ids);
    let presentation = &b.server_presentation;
    let name = if presentation.name.trim().is_empty() {
        b.server_name.clone()
    } else {
        presentation.name.clone()
    };
    let asset = |kind: &str| {
        b.assets
            .iter()
            .find(|a| a.kind == kind && a.name == "community")
            .map(|a| format!("v{}", a.version))
    };
    let system = presentation
        .system_channel_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .map(|id| view.channel_id(ids, id));
    let rules = presentation
        .welcome_channel_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .map(|id| view.channel_id(ids, id));
    json!({
        "id": guild,
        "name": name,
        "icon": asset("server_icon"),
        "banner": asset("server_banner"),
        "splash": null,
        "embed_splash": null,
        "splash_card_alignment": 0,
        "vanity_url_code": null,
        // An older server names no owner. An id that matches no member keeps
        // Fluxer from giving anyone owner-only powers there.
        "owner_id": b.owner_id.as_deref().map_or_else(|| guild.clone(), |owner| view.user_id(ids, owner)),
        "system_channel_id": system,
        "system_channel_flags": 0,
        "rules_channel_id": rules,
        "afk_channel_id": null,
        "afk_timeout": 0,
        "features": caps.features(),
        "badge_ids": [],
        "verification_level": 0,
        "mfa_level": 0,
        "nsfw_level": 0,
        "nsfw": false,
        "content_warning_level": 0,
        "explicit_content_filter": 0,
        "default_message_notifications": 1,
        "disabled_operations": 0,
        "self_assignable_role_sections": [],
        "relay_accent": presentation.accent,
        "relay_description": presentation.description,
    })
}

fn role_json(id: String, name: &str, color: u32, position: i64, bits: u64) -> Value {
    json!({
        "id": id,
        "name": name,
        "color": color,
        "position": position,
        "permissions": bits.to_string(),
        "hoist": false,
        "mentionable": false,
        "icon": null,
        "unicode_emoji": null,
    })
}

/// Every role of the community: `@everyone` (Relay's `member`), the two
/// built-in roles above the custom ones, and the custom roles.
pub fn roles(ids: &mut dyn Ids, view: &CommunityView, caps: &Capabilities) -> Vec<Value> {
    let builtin = view.builtin(ids);
    let mut custom: Vec<&CommunityRole> = view.bootstrap.roles.iter().collect();
    custom.sort_by_key(|role| (role.position, role.id.clone()));
    let mut list = vec![role_json(
        builtin.everyone,
        "@everyone",
        0,
        0,
        perms::expand(MEMBER_BITS, caps),
    )];
    for (index, role) in custom.iter().enumerate() {
        let id = view.role_id(ids, &role.id);
        list.push(role_json(
            id,
            &role.name,
            role.color,
            index as i64 + 1,
            perms::expand(role.permissions, caps),
        ));
    }
    // Fixed positions above every custom role (Relay allows 1 to 1000), so
    // adding a custom role does not move them.
    list.push(role_json(
        builtin.moderator,
        "Moderator",
        0,
        1001,
        perms::expand(MODERATOR_BITS, caps),
    ));
    list.push(role_json(
        builtin.admin,
        "Administrator",
        0,
        1002,
        perms::expand(ADMIN_BITS, caps),
    ));
    list
}

/// The member's role ids, without `@everyone`.
pub fn member_roles(ids: &mut dyn Ids, view: &CommunityView, user: &User) -> Vec<String> {
    let builtin = view.builtin(ids);
    let mut list = Vec::new();
    match user.role.as_str() {
        "admin" => list.push(builtin.admin),
        "moderator" => list.push(builtin.moderator),
        _ => {}
    }
    if let Some(assigned) = view
        .bootstrap
        .member_roles
        .iter()
        .find(|entry| entry.user_id == user.id)
    {
        for role in &assigned.role_ids {
            if view.bootstrap.roles.iter().any(|r| &r.id == role) {
                list.push(view.role_id(ids, role));
            }
        }
    }
    list
}

/// A minimal UserPartial. The foundation's user mapping replaces this where
/// it has more (avatars, the own account).
pub fn user_partial(ids: &mut dyn Ids, view: &CommunityView, user: &User) -> Value {
    let display = user.profile.display_name.trim();
    json!({
        "id": view.user_id(ids, &user.id),
        "username": user.username,
        "discriminator": "0000",
        "global_name": if display.is_empty() { Value::Null } else { json!(display) },
        "avatar": crate::people::users::avatar_hash(user),
        "avatar_color": null,
        "flags": 0,
    })
}

fn admin_row<'a>(view: &'a CommunityView, user: &str) -> Option<&'a AdminMember> {
    view.admin_members?.iter().find(|m| m.id == user)
}

/// A GuildMember.
pub fn member(ids: &mut dyn Ids, view: &CommunityView, user: &User) -> Value {
    let timeout = admin_row(view, &user.id)
        .and_then(|row| row.timeout_until_ms)
        .filter(|until| *until > view.now_ms)
        .map(iso_ms);
    let mention_flags = if user.id == view.bootstrap.user.id {
        view.reply_mention
    } else {
        0
    };
    json!({
        "user": user_partial(ids, view, user),
        "mention_flags": mention_flags,
        "nick": null,
        "roles": member_roles(ids, view, user),
        "joined_at": UNKNOWN_TIME,
        "mute": false,
        "deaf": false,
        "communication_disabled_until": timeout,
    })
}

/// The Fluxer type of a Relay channel, or `None` when it is not a channel of
/// the guild's own list (threads, groups, a voice channel's text chat).
pub fn type_of(view: &CommunityView, channel: &Channel) -> Option<u8> {
    if channel.voice_parent_id.is_some() {
        return None;
    }
    let conversation = view
        .bootstrap
        .conversations
        .iter()
        .find(|c| c.channel_id == channel.id);
    match conversation.map(|c| c.kind.as_str()) {
        Some("forum") => Some(channel_type::GUILD_FORUM),
        Some("announcement") => Some(channel_type::GUILD_ANNOUNCEMENT),
        Some("stage") => Some(channel_type::GUILD_STAGE_VOICE),
        Some(_) => None,
        None => match channel.kind.as_str() {
            "text" => Some(channel_type::GUILD_TEXT),
            "voice" => Some(channel_type::GUILD_VOICE),
            _ => None,
        },
    }
}

/// Where a Relay invitation lands. Relay invitations are for the whole
/// community, but Fluxer's invite objects always name a channel: the one the
/// invitation was made in, else the system channel, else the first text
/// channel.
pub fn landing_channel(ids: &mut dyn Ids, view: &CommunityView, preferred: Option<&str>) -> Value {
    let b = view.bootstrap;
    let find = |id: &str| {
        b.channels
            .iter()
            .find(|c| c.id == id && type_of(view, c).is_some())
    };
    let pick = preferred
        .and_then(find)
        .or_else(|| {
            b.server_presentation
                .system_channel_id
                .as_deref()
                .and_then(find)
        })
        .or_else(|| {
            b.channels
                .iter()
                .find(|c| type_of(view, c) == Some(channel_type::GUILD_TEXT))
        });
    match pick {
        Some(channel) => json!({
            "id": view.channel_id(ids, &channel.id),
            "name": channel.name,
            "type": type_of(view, channel).unwrap_or(channel_type::GUILD_TEXT),
        }),
        None => placeholder_channel(),
    }
}

/// For an invitation whose community Relay has not checked yet.
pub fn placeholder_channel() -> Value {
    json!({"id": "0", "name": "", "type": channel_type::GUILD_TEXT})
}

/// Relay's four channel bits from a rule's flags.
pub fn channel_bits(read: bool, send: bool, join: bool, stream: bool) -> u32 {
    [
        (read, relay_protocol::PERMISSION_READ),
        (send, relay_protocol::PERMISSION_SEND),
        (join, relay_protocol::PERMISSION_JOIN),
        (stream, relay_protocol::PERMISSION_STREAM),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .fold(0, |bits, (_, bit)| bits | bit)
}

/// Permission overwrites for one channel. With the real rules (managers) they
/// are translated one by one; without them (everyone else) the account's own
/// access, which Relay already computed, becomes one overwrite for itself.
pub fn overwrites(
    ids: &mut dyn Ids,
    view: &CommunityView,
    caps: &Capabilities,
    channel: &Channel,
) -> Vec<Value> {
    let mut list = Vec::new();
    match view.channel_rules.get(&channel.id) {
        Some(rules) => {
            let builtin = view.builtin(ids);
            let mut has_member_rule = false;
            for rule in rules {
                let bits = channel_bits(rule.read, rule.send, rule.join, rule.stream);
                let (allow, deny) = perms::overwrite_bits(bits, caps);
                let (id, kind) = match (rule.subject_kind.as_str(), rule.subject_id.as_str()) {
                    ("role", "member") => {
                        has_member_rule = true;
                        (builtin.everyone.clone(), 0)
                    }
                    ("role", "moderator") => (builtin.moderator.clone(), 0),
                    ("role", "admin") => (builtin.admin.clone(), 0),
                    ("role", custom) => (view.role_id(ids, custom), 0),
                    ("user", user) => (view.user_id(ids, user), 1),
                    _ => continue,
                };
                list.push(json!({"id": id, "type": kind, "allow": allow.to_string(), "deny": deny.to_string()}));
            }
            if channel.visibility == "private" && !has_member_rule {
                list.push(json!({
                    "id": builtin.everyone,
                    "type": 0,
                    "allow": "0",
                    "deny": fluxer::VIEW_CHANNEL.to_string(),
                }));
            }
        }
        None => {
            if view.has(relay_protocol::PERMISSION_ADMIN) {
                return list;
            }
            let bits = channel_bits(true, channel.can_send, channel.can_join, channel.can_stream);
            let (allow, deny) = perms::overwrite_bits(bits & RELAY_CHANNEL_BITS, caps);
            list.push(json!({"id": view.user_id(ids, &view.bootstrap.user.id), "type": 1, "allow": allow.to_string(), "deny": deny.to_string()}));
        }
    }
    list
}

/// A guild channel. `None` for Relay channels that are not in the guild list.
pub fn channel(
    ids: &mut dyn Ids,
    view: &CommunityView,
    caps: &Capabilities,
    channel: &Channel,
) -> Option<Value> {
    let kind = type_of(view, channel)?;
    let parent = channel
        .category_id
        .as_deref()
        .filter(|id| view.category(id).is_some())
        .map(|id| view.channel_id(ids, id));
    Some(json!({
        "id": view.channel_id(ids, &channel.id),
        "guild_id": view.guild_id(ids),
        "type": kind,
        "name": channel.name,
        "topic": if channel.topic.is_empty() { Value::Null } else { json!(channel.topic) },
        "position": channel.position,
        "parent_id": parent,
        "rate_limit_per_user": channel.slowmode_seconds,
        "nsfw": false,
        "permission_overwrites": overwrites(ids, view, caps, channel),
    }))
}

/// A Relay category as a Fluxer category channel.
pub fn category(ids: &mut dyn Ids, view: &CommunityView, category: &Category) -> Value {
    json!({
        "id": view.channel_id(ids, &category.id),
        "guild_id": view.guild_id(ids),
        "type": channel_type::GUILD_CATEGORY,
        "name": category.name,
        "position": category.position,
        "parent_id": null,
        "nsfw": false,
        "permission_overwrites": [],
    })
}

/// Every channel and category of the guild, in Relay's order.
pub fn channels(ids: &mut dyn Ids, view: &CommunityView, caps: &Capabilities) -> Vec<Value> {
    let mut list: Vec<Value> = view
        .categories
        .iter()
        .map(|c| category(ids, view, c))
        .collect();
    for c in &view.bootstrap.channels {
        if let Some(value) = channel(ids, view, caps, c) {
            list.push(value);
        }
    }
    list
}

fn asset_snowflake(ids: &mut dyn Ids, view: &CommunityView, asset: &MediaAsset) -> String {
    let kind = if asset.kind == "sticker" {
        Kind::Sticker
    } else {
        Kind::Emoji
    };
    ids.snowflake(kind, &view.key(&asset.id), view.now_ms)
}

pub fn emojis(ids: &mut dyn Ids, view: &CommunityView) -> Vec<Value> {
    let mut list = Vec::new();
    for asset in view.bootstrap.assets.iter().filter(|a| a.kind == "emoji") {
        let id = asset_snowflake(ids, view, asset);
        let mut value = json!({"id": id, "name": asset.name, "animated": false, "nsfw": false});
        if let Some(owner) = view.member(&asset.owner_id) {
            value["user"] = user_partial(ids, view, owner);
        }
        list.push(value);
    }
    list
}

pub fn stickers(ids: &mut dyn Ids, view: &CommunityView) -> Vec<Value> {
    let mut list = Vec::new();
    for asset in view.bootstrap.assets.iter().filter(|a| a.kind == "sticker") {
        let id = asset_snowflake(ids, view, asset);
        let mut value = json!({
            "id": id, "name": asset.name, "description": "", "tags": [],
            "animated": false, "nsfw": false,
        });
        if let Some(owner) = view.member(&asset.owner_id) {
            value["user"] = user_partial(ids, view, owner);
        }
        list.push(value);
    }
    list
}

/// The asset behind an emoji or sticker snowflake.
pub fn asset_by_snowflake<'a>(
    ids: &mut dyn Ids,
    view: &'a CommunityView,
    kind: &str,
    snowflake: &str,
) -> Option<&'a MediaAsset> {
    let wanted = if kind == "sticker" {
        Kind::Sticker
    } else {
        Kind::Emoji
    };
    let key = ids.relay_id(wanted, snowflake)?;
    view.bootstrap
        .assets
        .iter()
        .find(|a| a.kind == kind && view.key(&a.id) == key)
}

/// A user known by Relay id only (banned people are not in the bootstrap).
fn someone(ids: &mut dyn Ids, view: &CommunityView, id: &str, username: &str) -> Value {
    match view.member(id) {
        Some(user) => user_partial(ids, view, user),
        None => json!({
            "id": view.user_id(ids, id),
            "username": username,
            "discriminator": "0000",
            "global_name": null,
            "avatar": null,
            "avatar_color": null,
            "flags": 0,
        }),
    }
}

/// `GET /guilds/{g}/bans` from `GET /api/members` and, when known, the audit log.
pub fn bans(
    ids: &mut dyn Ids,
    view: &CommunityView,
    members: &[AdminMember],
    audit: &[AuditEntry],
) -> Vec<Value> {
    let guild = view.guild_id(ids);
    let mut list = Vec::new();
    for row in members.iter().filter(|m| m.status == "banned") {
        let last = audit
            .iter()
            .filter(|e| e.action == "member.updated" && e.target_id == row.id)
            .max_by_key(|e| e.sequence);
        let moderator = match last {
            Some(entry) => view.user_id(ids, &entry.actor_id),
            None => guild.clone(),
        };
        list.push(json!({
            "user": someone(ids, view, &row.id, &row.username),
            "reason": null,
            "moderator_id": moderator,
            "banned_at": last.map(|e| e.created_at.clone()).unwrap_or_else(|| UNKNOWN_TIME.into()),
            "expires_at": null,
        }));
    }
    list
}

/// Fluxer's audit log action type for a Relay audit action, or `None` for
/// actions Fluxer's list cannot show (Relay's own "Community log" shows them).
pub fn audit_action(action: &str) -> Option<u16> {
    Some(match action {
        "server.updated" | "server.protection" | "chat_features.updated" => 1,
        "channel.created" | "category.created" | "conversation.created" => 10,
        "channel.updated" | "channel.moved" | "category.updated" | "category.moved" => 11,
        "channel.deleted" | "category.deleted" => 12,
        "channel.permissions.updated" => 14,
        "member.updated" | "member.timeout" | "member.timeout_lifted" => 24,
        "member.roles.updated" => 25,
        "role.created" => 30,
        "role.updated" => 31,
        "role.deleted" => 32,
        "invite.created" => 40,
        "invite.revoked" => 42,
        "webhook.created" => 50,
        "webhook.updated" | "webhook.secret_replaced" => 51,
        "webhook.deleted" => 52,
        "asset.saved" => 60,
        "asset.renamed" => 61,
        "asset.removed" => 62,
        "message.deleted" => 72,
        "message.pinned" => 74,
        "message.unpinned" => 75,
        "stage.speaker" => 84,
        _ => return None,
    })
}

/// Filters Fluxer's audit log tab sends (`user_id`, `action_type`, `before`,
/// `limit`), applied to Relay's last 200 entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditQuery {
    pub user_id: Option<String>,
    pub action_type: Option<u16>,
    pub before: Option<String>,
    pub limit: Option<usize>,
}

/// `GET /guilds/{g}/audit-logs`.
pub fn audit_log(
    ids: &mut dyn Ids,
    view: &CommunityView,
    entries: &[AuditEntry],
    query: &AuditQuery,
) -> Value {
    let mut sorted: Vec<&AuditEntry> = entries.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.sequence));
    let before: Option<u64> = query.before.as_deref().and_then(|b| b.parse().ok());
    let mut list = Vec::new();
    let mut seen = Vec::new();
    for entry in sorted {
        let Some(action) = audit_action(&entry.action) else {
            continue;
        };
        let id = ids.snowflake(
            Kind::Other,
            &format!(
                "guild_admin/audit/{}",
                view.key(&entry.sequence.to_string())
            ),
            // The client shows the entry's time from its id.
            super::routes::parse_iso_ms(&entry.created_at).unwrap_or(view.now_ms),
        );
        if before.is_some_and(|b| id.parse::<u64>().is_ok_and(|n| n >= b)) {
            continue;
        }
        let actor = view.user_id(ids, &entry.actor_id);
        if query.user_id.as_ref().is_some_and(|u| *u != actor)
            || query.action_type.is_some_and(|a| a != action)
        {
            continue;
        }
        let target = audit_target(ids, view, &entry.action, &entry.target_id);
        list.push(json!({
            "id": id,
            "action_type": action,
            "user_id": actor,
            "target_id": target,
            "changes": [],
            "reason": null,
        }));
        if !seen.contains(&entry.actor_id) {
            seen.push(entry.actor_id.clone());
        }
        if entry.action.starts_with("member.") && !seen.contains(&entry.target_id) {
            seen.push(entry.target_id.clone());
        }
        if list.len() >= query.limit.unwrap_or(50).clamp(1, 100) {
            break;
        }
    }
    let users: Vec<Value> = seen
        .iter()
        .filter_map(|id| view.member(id))
        .map(|user| user_partial(ids, view, user))
        .collect();
    json!({"audit_log_entries": list, "users": users, "webhooks": [], "integrations": []})
}

fn audit_target(ids: &mut dyn Ids, view: &CommunityView, action: &str, target: &str) -> Value {
    let family = action.split('.').next().unwrap_or_default();
    match family {
        "channel" | "category" | "conversation" => json!(view.channel_id(ids, target)),
        "member" => json!(view.user_id(ids, target)),
        "role" => json!(view.role_id(ids, target)),
        "server" | "chat_features" => json!(view.guild_id(ids)),
        "webhook" => json!(ids.snowflake(Kind::Webhook, &view.key(target), view.now_ms)),
        // Invite hashes, message ids and assets: no object the client can open.
        _ => Value::Null,
    }
}

/// A Relay webhook (`relay_protocol::chat_features::Webhook`) as Fluxer's.
pub fn webhook(ids: &mut dyn Ids, view: &CommunityView, hook: &Value) -> Value {
    let text = |name: &str| hook[name].as_str().unwrap_or_default().to_owned();
    let creator = text("created_by");
    let user = match view.member(&creator) {
        Some(u) => user_partial(ids, view, u),
        None => Value::Null,
    };
    json!({
        "id": ids.snowflake(Kind::Webhook, &view.key(&text("id")), view.now_ms),
        "guild_id": view.guild_id(ids),
        "channel_id": view.channel_id(ids, &text("channel_id")),
        "name": text("name"),
        "avatar": null,
        "token": null,
        "user": user,
    })
}
