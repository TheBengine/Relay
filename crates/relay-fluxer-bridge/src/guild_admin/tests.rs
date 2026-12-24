use super::caps::{Capabilities, FEATURE_ENCRYPTED, FEATURE_OPEN, FEATURE_WEBHOOKS};
use super::invites::{Handles, Origin};
use super::model::{self, channel_type};
use super::perms::{self, fluxer};
use super::plan::{respond, Fetch, Method, Mode, Plan, RelayCall, Reply};
use super::routes::{self, follow_up_path, parse_iso_ms, route};
use super::view::{AdminMember, Category, CommunityView};
use super::{events, reports};
use crate::ids::{IdMap, Kind};
use crate::{Ids, Request, Response};
use relay_protocol::{
    chat_features, AuditEntry, Bootstrap, Channel, ChannelPermission, CommunityRole,
    ConversationInfo, MediaAsset, MemberRoles, ProtectionLevel, User, PERMISSION_ADMIN,
    PERMISSION_ALL, PERMISSION_CHANNELS, PERMISSION_INVITES, PERMISSION_JOIN, PERMISSION_MEMBERS,
    PERMISSION_MESSAGES, PERMISSION_READ, PERMISSION_ROLES, PERMISSION_SEND, PERMISSION_STREAM,
};
use serde_json::{json, Value};
use std::collections::HashMap;

const NOW: u64 = 1_765_450_000_000;

fn user(id: &str, role: &str) -> User {
    User {
        id: id.into(),
        username: id.into(),
        role: role.into(),
        profile: Default::default(),
    }
}

fn channel(id: &str, kind: &str) -> Channel {
    Channel {
        id: id.into(),
        name: id.into(),
        kind: kind.into(),
        topic: String::new(),
        visibility: "public".into(),
        can_send: true,
        can_join: true,
        can_stream: true,
        ..Default::default()
    }
}

/// An encrypted community: Ana (admin, this account), Bo (moderator),
/// Cy (member with the custom role "Helpers").
fn bootstrap() -> Bootstrap {
    let mut b = Bootstrap {
        server_id: "srv".into(),
        server_name: "Fallback".into(),
        user: user("ana", "admin"),
        permissions: PERMISSION_ALL,
        members: vec![
            user("ana", "admin"),
            user("bo", "moderator"),
            user("cy", "member"),
        ],
        channels: vec![
            channel("general", "text"),
            channel("lounge", "voice"),
            channel("forum-1", "text"),
            channel("thread-1", "text"),
            Channel {
                voice_parent_id: Some("lounge".into()),
                ..channel("lounge-chat", "text")
            },
        ],
        roles: vec![CommunityRole {
            id: "helpers".into(),
            name: "Helpers".into(),
            color: 0x3366ff,
            position: 5,
            permissions: PERMISSION_READ | PERMISSION_SEND | PERMISSION_MESSAGES,
        }],
        member_roles: vec![MemberRoles {
            user_id: "cy".into(),
            role_ids: vec!["helpers".into()],
        }],
        conversations: vec![
            ConversationInfo {
                channel_id: "forum-1".into(),
                kind: "forum".into(),
                owner_id: "ana".into(),
                parent_id: None,
                archived: false,
                member_ids: vec![],
            },
            ConversationInfo {
                channel_id: "thread-1".into(),
                kind: "thread".into(),
                owner_id: "ana".into(),
                parent_id: Some("general".into()),
                archived: false,
                member_ids: vec![],
            },
        ],
        assets: vec![MediaAsset {
            id: "asset-1".into(),
            kind: "emoji".into(),
            name: "wave".into(),
            owner_id: "bo".into(),
            version: 3,
            url: "/api/assets/emoji/wave?v=3".into(),
        }],
        ..Default::default()
    };
    b.server_presentation.name = "Ana's place".into();
    b
}

fn open(mut b: Bootstrap) -> Bootstrap {
    b.protection.level = ProtectionLevel::Open;
    b.chat_features.available = true;
    b.capabilities
        .push(chat_features::WEBHOOKS_CAPABILITY.into());
    b
}

struct Fixture {
    bootstrap: Bootstrap,
    categories: Vec<Category>,
    rules: HashMap<String, Vec<ChannelPermission>>,
    admin: Option<Vec<AdminMember>>,
}

impl Fixture {
    fn new(bootstrap: Bootstrap) -> Self {
        Self {
            bootstrap,
            categories: vec![Category {
                id: "cat-1".into(),
                name: "Talk".into(),
                position: 0,
            }],
            rules: HashMap::new(),
            admin: None,
        }
    }

    fn view(&self) -> CommunityView<'_> {
        CommunityView {
            bootstrap: &self.bootstrap,
            categories: &self.categories,
            channel_rules: &self.rules,
            admin_members: self.admin.as_deref(),
            reply_mention: 2,
            now_ms: NOW,
        }
    }
}

fn ids() -> (tempfile::TempDir, IdMap) {
    let dir = tempfile::tempdir().unwrap();
    let map = IdMap::open(dir.path()).unwrap();
    (dir, map)
}

fn request(method: &str, path: &str, body: Value) -> Request {
    Request {
        method: method.into(),
        path: path.into(),
        query: vec![],
        body,
        raw: vec![],
    }
}

fn run(fixture: &Fixture, ids: &mut IdMap, method: &str, path: &str, body: Value) -> Option<Plan> {
    let view = fixture.view();
    route(
        &request(method, path, body),
        ids,
        &[view],
        &mut Handles::default(),
    )
}

fn relay_calls(plan: Option<Plan>) -> Vec<RelayCall> {
    match plan {
        Some(Plan::Calls {
            calls, server_id, ..
        }) => {
            assert_eq!(server_id, "srv");
            calls
        }
        other => panic!("expected Relay calls, got {other:?}"),
    }
}

fn answered(plan: Option<Plan>) -> Response {
    match plan {
        Some(Plan::Answer(response)) => response,
        other => panic!("expected an answer, got {other:?}"),
    }
}

fn guild(f: &Fixture, ids: &mut IdMap) -> String {
    f.view().guild_id(ids)
}

// ---- permissions and capabilities ----

#[test]
fn every_relay_bit_survives_the_round_trip() {
    let caps = Capabilities::of(&open(bootstrap()));
    for bit in [
        PERMISSION_READ,
        PERMISSION_SEND,
        PERMISSION_JOIN,
        PERMISSION_STREAM,
        PERMISSION_CHANNELS,
        PERMISSION_MESSAGES,
        PERMISSION_MEMBERS,
        PERMISSION_INVITES,
        PERMISSION_ROLES,
        PERMISSION_ADMIN,
    ] {
        assert_eq!(perms::collapse(perms::expand(bit, &caps)), bit, "bit {bit}");
    }
    assert_eq!(
        perms::collapse(perms::expand(PERMISSION_ALL, &caps)),
        PERMISSION_ALL
    );
}

#[test]
fn fluxer_bits_relay_cannot_hold_are_dropped() {
    let only_extras = fluxer::EMBED_LINKS | fluxer::ATTACH_FILES | fluxer::VIEW_AUDIT_LOG;
    assert_eq!(perms::collapse(only_extras), 0);
    assert_eq!(perms::collapse(fluxer::BAN_MEMBERS), PERMISSION_MEMBERS);
    assert_eq!(perms::collapse(fluxer::MANAGE_GUILD), PERMISSION_ADMIN);
    assert_eq!(perms::parse(&json!("2048")), fluxer::SEND_MESSAGES);
    assert_eq!(perms::parse(&json!(null)), 0);
}

#[test]
fn webhooks_and_previews_are_granted_only_in_open_communities() {
    let encrypted = Capabilities::of(&bootstrap());
    assert!(encrypted.encrypted && !encrypted.webhooks && !encrypted.link_previews);
    assert_eq!(encrypted.features(), [FEATURE_ENCRYPTED]);
    assert_eq!(
        perms::expand(PERMISSION_CHANNELS, &encrypted) & fluxer::MANAGE_WEBHOOKS,
        0
    );
    assert_eq!(
        perms::expand(PERMISSION_SEND, &encrypted) & fluxer::EMBED_LINKS,
        0
    );

    let mut b = open(bootstrap());
    b.chat_features.settings.link_previews = true;
    let open = Capabilities::of(&b);
    assert!(!open.encrypted && open.webhooks && open.link_previews && !open.community_search);
    assert_eq!(
        open.features(),
        [FEATURE_OPEN, FEATURE_WEBHOOKS, "RELAY_LINK_PREVIEWS"]
    );
    assert_ne!(
        perms::expand(PERMISSION_CHANNELS, &open) & fluxer::MANAGE_WEBHOOKS,
        0
    );
    assert_ne!(
        perms::expand(PERMISSION_SEND, &open) & fluxer::EMBED_LINKS,
        0
    );
}

#[test]
fn settings_kept_while_encrypted_do_not_switch_features_on() {
    let mut b = bootstrap();
    b.chat_features.settings.link_previews = true;
    b.chat_features.settings.community_search = true;
    b.capabilities
        .push(chat_features::WEBHOOKS_CAPABILITY.into());
    assert_eq!(Capabilities::of(&b).features(), [FEATURE_ENCRYPTED]);
}

// ---- model ----

#[test]
fn an_older_server_gives_nobody_owner_powers() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let props = model::properties(&mut ids, &view, &Capabilities::of(&f.bootstrap));
    assert_eq!(props["name"], "Ana's place");
    assert_eq!(props["owner_id"], props["id"]);
    for member in &f.bootstrap.members {
        assert_ne!(props["owner_id"], json!(view.user_id(&mut ids, &member.id)));
    }
    assert_eq!(props["features"], json!([FEATURE_ENCRYPTED]));
    // Same guild id as the foundation's guild for this server.
    let scope = crate::world::Scope {
        server_id: "srv",
        own_user_id: "ana",
        now_ms: NOW,
    };
    assert_eq!(props["id"], json!(scope.guild_id(&mut ids)));
}

#[test]
fn roles_have_everyone_builtins_and_custom_in_order() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let roles = model::roles(&mut ids, &view, &caps);
    let names: Vec<&str> = roles.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["@everyone", "Helpers", "Moderator", "Administrator"]
    );
    assert_eq!(roles[0]["id"], json!(view.guild_id(&mut ids)));
    let positions: Vec<i64> = roles
        .iter()
        .map(|r| r["position"].as_i64().unwrap())
        .collect();
    assert_eq!(positions, [0, 1, 1001, 1002]);
    assert_eq!(
        perms::collapse(perms::parse(&roles[3]["permissions"])),
        PERMISSION_ALL
    );
    // Role ids are stable between calls.
    assert_eq!(model::roles(&mut ids, &view, &caps), roles);
}

#[test]
fn members_carry_their_builtin_and_custom_roles() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let builtin = view.builtin(&mut ids);
    let helpers = view.role_id(&mut ids, "helpers");
    assert_eq!(
        model::member_roles(&mut ids, &view, &f.bootstrap.members[0]),
        [builtin.admin]
    );
    assert_eq!(
        model::member_roles(&mut ids, &view, &f.bootstrap.members[1]),
        [builtin.moderator]
    );
    assert_eq!(
        model::member_roles(&mut ids, &view, &f.bootstrap.members[2]),
        [helpers]
    );
    let me = model::member(&mut ids, &view, &f.bootstrap.members[0]);
    // The signed-in person is the foundation's one own-user snowflake.
    let own = crate::world::Scope {
        server_id: "srv",
        own_user_id: "ana",
        now_ms: NOW,
    }
    .user_id(&mut ids, "ana");
    assert_eq!(me["user"]["id"], json!(own));
    // Only the person's own preference is known here.
    assert_eq!(me["mention_flags"], 2);
    let other = model::member(&mut ids, &view, &f.bootstrap.members[1]);
    assert_eq!(other["mention_flags"], 0);
    assert_eq!(view.relay_user(&ids, &own).as_deref(), Some("ana"));
}

#[test]
fn a_community_keeps_its_own_reply_mention_preference() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = f.view().guild_id(&mut ids);
    let path = format!("/guilds/{g}/members/@me");
    assert_eq!(
        run(&f, &mut ids, "PATCH", &path, json!({"mention_flags": 1})),
        Some(Plan::ReplyMention {
            server_id: "srv".into(),
            flags: 1
        })
    );
    for (body, status) in [
        (json!({"mention_flags": 9}), 400),
        (json!({"nick": "x"}), 404),
    ] {
        assert_eq!(
            answered(run(&f, &mut ids, "PATCH", &path, body)).status,
            status
        );
    }
}

#[test]
fn channel_kinds_map_and_non_guild_channels_are_left_out() {
    let mut f = Fixture::new(bootstrap());
    f.bootstrap.channels[0].category_id = Some("cat-1".into());
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let list = model::channels(&mut ids, &view, &caps);
    let kinds: Vec<(String, u64)> = list
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap().to_owned(),
                c["type"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("Talk".into(), channel_type::GUILD_CATEGORY as u64),
            ("general".into(), channel_type::GUILD_TEXT as u64),
            ("lounge".into(), channel_type::GUILD_VOICE as u64),
            ("forum-1".into(), channel_type::GUILD_FORUM as u64),
        ]
    );
    assert_eq!(list[1]["parent_id"], list[0]["id"]);
}

#[test]
fn manager_sees_relay_rules_as_overwrites() {
    let mut f = Fixture::new(bootstrap());
    f.bootstrap.channels[0].visibility = "private".into();
    f.rules.insert(
        "general".into(),
        vec![
            ChannelPermission {
                subject_kind: "role".into(),
                subject_id: "helpers".into(),
                read: true,
                send: true,
                join: false,
                stream: false,
            },
            ChannelPermission {
                subject_kind: "user".into(),
                subject_id: "cy".into(),
                read: true,
                send: false,
                join: false,
                stream: false,
            },
        ],
    );
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let list = model::overwrites(&mut ids, &view, &caps, &f.bootstrap.channels[0]);
    assert_eq!(list.len(), 3);
    assert_eq!(list[0]["id"], json!(view.role_id(&mut ids, "helpers")));
    assert_eq!(list[0]["type"], 0);
    let allow = perms::parse(&list[0]["allow"]);
    let deny = perms::parse(&list[0]["deny"]);
    assert_eq!(perms::collapse(allow), PERMISSION_READ | PERMISSION_SEND);
    assert_eq!(perms::collapse(deny), PERMISSION_JOIN | PERMISSION_STREAM);
    assert_eq!(allow & deny, 0);
    assert_eq!(list[1]["type"], 1);
    assert_eq!(list[1]["id"], json!(view.user_id(&mut ids, "cy")));
    // Private, with no rule for everyone: everyone may not see it.
    assert_eq!(list[2]["id"], json!(view.guild_id(&mut ids)));
    assert_eq!(perms::parse(&list[2]["deny"]), fluxer::VIEW_CHANNEL);
}

#[test]
fn a_member_without_rule_access_gets_its_own_access_as_one_overwrite() {
    let mut b = bootstrap();
    b.user = user("cy", "member");
    b.permissions = 15;
    b.channels[0].can_send = false;
    let f = Fixture::new(b);
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let list = model::overwrites(&mut ids, &view, &caps, &f.bootstrap.channels[0]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], json!(view.user_id(&mut ids, "cy")));
    assert_eq!(list[0]["type"], 1);
    let allow = perms::collapse(perms::parse(&list[0]["allow"]));
    assert_eq!(allow, PERMISSION_READ | PERMISSION_JOIN | PERMISSION_STREAM);
}

// ---- REST routes ----

#[test]
fn other_areas_paths_are_left_alone_and_unknown_guilds_are_404() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    assert_eq!(run(&f, &mut ids, "GET", "/users/@me", Value::Null), None);
    let thread = f.view().channel_id(&mut ids, "thread-1");
    assert_eq!(
        run(
            &f,
            &mut ids,
            "GET",
            &format!("/channels/{thread}/messages"),
            Value::Null
        ),
        None
    );
    assert_eq!(
        run(
            &f,
            &mut ids,
            "PATCH",
            &format!("/channels/{thread}"),
            json!({"name": "x"})
        ),
        None
    );
    let response = answered(run(&f, &mut ids, "GET", "/guilds/999/roles", Value::Null));
    assert_eq!(response.status, 404);
    assert_eq!(response.body["code"], "UNKNOWN_GUILD");
}

#[test]
fn the_owner_is_named_and_can_hand_the_community_over() {
    let mut b = bootstrap();
    let (ana, other) = (b.members[0].id.clone(), b.members[1].id.clone());
    b.owner_id = Some(ana.clone());
    let f = Fixture::new(b);
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let view = f.view();
    let props = model::properties(&mut ids, &view, &Capabilities::of(&f.bootstrap));
    assert_eq!(props["owner_id"], json!(view.user_id(&mut ids, &ana)));
    let to = view.user_id(&mut ids, &other);
    let path = format!("/guilds/{g}/transfer-ownership");
    let calls = relay_calls(run(&f, &mut ids, "POST", &path, json!({"new_owner_id": to})));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].path, "/api/community/owner");
    assert_eq!(calls[0].body, json!({"user_id": other}));
    assert_eq!(answered(run(&f, &mut ids, "POST", &path, json!({"new_owner_id": "1"}))).status, 400);
}

#[test]
fn an_invitation_goes_only_to_a_direct_conversation() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let path = format!("/guilds/{g}/relay-invite");
    let channel = f.view().channel_id(&mut ids, "general");
    assert_eq!(answered(run(&f, &mut ids, "POST", &path, json!({"channel_id": channel}))).status, 400);
    let dm = Ids::snowflake(&mut ids, Kind::DmChannel, "bob", 0).to_string();
    assert!(matches!(
        run(&f, &mut ids, "POST", &path, json!({"channel_id": dm.clone()})),
        Some(Plan::SendInvite { to, .. }) if to == dm
    ));
}

#[test]
fn creating_a_server_goes_to_relays_host_flow() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let response = answered(run(&f, &mut ids, "POST", "/guilds", json!({"name": "x"})));
    assert_eq!(response.body["code"], "RELAY_HOST_FLOW");
}

#[test]
fn features_relay_lacks_answer_in_fluxers_error_shape() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    for (method, path) in [
        ("GET", format!("/guilds/{g}/vanity-url")),
        ("PUT", format!("/guilds/{g}/self-assignable-roles")),
        ("POST", format!("/guilds/{g}/emojis/clone")),
        ("GET", "/discovery/guilds".to_owned()),
    ] {
        let response = answered(run(&f, &mut ids, method, &path, json!({})));
        assert_eq!(response.status, 404, "{path}");
        assert!(response.body["message"]
            .as_str()
            .unwrap()
            .starts_with("Relay does not support"));
    }
}

#[test]
fn renaming_the_server_sends_the_whole_presentation() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let general = f.view().channel_id(&mut ids, "general");
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/guilds/{g}"),
        json!({"name": "New name", "system_channel_id": general, "icon": "data:image/png;base64,QUJD"}),
    ));
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].method, Method::Patch);
    assert_eq!(calls[0].path, "/api/server-settings");
    assert_eq!(calls[0].body["name"], "New name");
    assert_eq!(calls[0].body["system_channel_id"], "general");
    assert_eq!(calls[0].body["accent"], 0x5865f2);
    assert_eq!(calls[1].path, "/api/assets/server_icon/community");
    assert_eq!(calls[1].body, json!({"image_base64": "QUJD"}));
    // The body is a valid ServerPresentation for Relay's server.
    serde_json::from_value::<relay_protocol::ServerPresentation>(calls[0].body.clone()).unwrap();
}

#[test]
fn creating_channels_of_each_kind() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let cat = f.view().channel_id(&mut ids, "cat-1");
    let text = relay_calls(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/channels"),
        json!({"type": 0, "name": "news", "parent_id": cat, "rate_limit_per_user": 30}),
    ));
    assert_eq!(text[0].path, "/api/channels");
    assert_eq!(text[0].body["kind"], "text");
    assert_eq!(text[0].body["category_id"], "cat-1");
    assert_eq!(text[0].body["slowmode_seconds"], 30);
    serde_json::from_value::<relay_protocol::CreateChannel>(text[0].body.clone()).unwrap();

    let category = relay_calls(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/channels"),
        json!({"type": 4, "name": "More"}),
    ));
    assert_eq!(category[0].path, "/api/categories");

    let forum = relay_calls(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/channels"),
        json!({"type": 15, "name": "Ideas", "parent_id": cat}),
    ));
    assert_eq!(forum[0].path, "/api/conversations");
    assert_eq!(forum[0].body, json!({"name": "Ideas", "kind": "forum"}));
    assert_eq!(forum[1].method, Method::Patch);
    assert_eq!(
        follow_up_path(&forum[1].path, &json!({"channel_id": "new-forum"})).unwrap(),
        "/api/channels/new-forum"
    );
    assert_eq!(forum[1].body, json!({"category_id": "cat-1"}));

    let media = answered(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/channels"),
        json!({"type": 16, "name": "m"}),
    ));
    assert_eq!(media.status, 404);
}

#[test]
fn a_private_channel_is_made_private_not_given_a_rule() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let helpers = f.view().role_id(&mut ids, "helpers");
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/channels"),
        json!({"type": 0, "name": "staff", "permission_overwrites": [
            {"id": g, "type": 0, "allow": "0", "deny": fluxer::VIEW_CHANNEL.to_string()},
            {"id": helpers, "type": 0, "allow": (fluxer::VIEW_CHANNEL | fluxer::SEND_MESSAGES).to_string(), "deny": "0"},
        ]}),
    ));
    assert_eq!(calls[0].body["visibility"], "private");
    assert_eq!(calls[1].path, format!("{}/permissions", routes::FOLLOW_UP));
    assert_eq!(
        calls[1].body,
        json!({"entries": [{"subject_kind": "role", "subject_id": "helpers", "read": true, "send": true, "join": false, "stream": false}]})
    );
}

#[test]
fn editing_an_overwrite_fetches_the_rules_first_then_replaces_one_entry() {
    let mut f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let general = f.view().channel_id(&mut ids, "general");
    let bo = f.view().user_id(&mut ids, "bo");
    let path = format!("/channels/{general}/permissions/{bo}");
    let body = json!({"type": 1, "allow": fluxer::VIEW_CHANNEL.to_string(), "deny": "0"});
    match run(&f, &mut ids, "PUT", &path, body.clone()) {
        Some(Plan::Fetch {
            what: Fetch::ChannelRules(id),
            ..
        }) => assert_eq!(id, "general"),
        other => panic!("expected a fetch, got {other:?}"),
    }
    f.rules.insert(
        "general".into(),
        vec![
            ChannelPermission {
                subject_kind: "user".into(),
                subject_id: "bo".into(),
                read: false,
                send: false,
                join: false,
                stream: false,
            },
            ChannelPermission {
                subject_kind: "role".into(),
                subject_id: "member".into(),
                read: true,
                send: true,
                join: true,
                stream: true,
            },
        ],
    );
    let calls = relay_calls(run(&f, &mut ids, "PUT", &path, body));
    assert_eq!(calls[0].path, "/api/channels/general/permissions");
    let entries = calls[0].body["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["subject_id"], "member");
    assert_eq!(
        entries[1],
        json!({"subject_kind": "user", "subject_id": "bo", "read": true, "send": false, "join": false, "stream": false})
    );
    serde_json::from_value::<relay_protocol::SetChannelPermissions>(calls[0].body.clone()).unwrap();

    let everyone = guild(&f, &mut ids);
    let removed = relay_calls(run(
        &f,
        &mut ids,
        "DELETE",
        &format!("/channels/{general}/permissions/{everyone}"),
        Value::Null,
    ));
    assert_eq!(removed[0].body["entries"].as_array().unwrap().len(), 1);
}

#[test]
fn channel_edits_and_slowmode_rules() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let general = f.view().channel_id(&mut ids, "general");
    let lounge = f.view().channel_id(&mut ids, "lounge");
    let cat = f.view().channel_id(&mut ids, "cat-1");
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/channels/{general}"),
        json!({"name": "chat", "topic": null, "parent_id": null}),
    ));
    assert_eq!(
        calls[0].body,
        json!({"name": "chat", "topic": "", "category_id": ""})
    );
    serde_json::from_value::<relay_protocol::EditChannel>(calls[0].body.clone()).unwrap();
    let voice = answered(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/channels/{lounge}"),
        json!({"rate_limit_per_user": 10}),
    ));
    assert_eq!(voice.status, 400);
    let nsfw = answered(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/channels/{general}"),
        json!({"nsfw": true}),
    ));
    assert_eq!(nsfw.status, 404);
    let category = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/channels/{cat}"),
        json!({"name": "Chat"}),
    ));
    assert_eq!(
        (category[0].method, category[0].path.as_str()),
        (Method::Patch, "/api/categories/cat-1")
    );
    let deleted = relay_calls(run(
        &f,
        &mut ids,
        "DELETE",
        &format!("/channels/{cat}"),
        Value::Null,
    ));
    assert_eq!(deleted[0].path, "/api/categories/cat-1");
}

/// Root: text a, b, voice lounge. Talk: text c, d, voice e, f. Then category
/// More.
fn arranged() -> Fixture {
    let mut f = Fixture::new(bootstrap());
    f.categories.push(Category {
        id: "cat-2".into(),
        name: "More".into(),
        position: 1,
    });
    let talk = Some("cat-1");
    f.bootstrap.channels = [
        ("a", "text", None, 0),
        ("b", "text", None, 1),
        ("lounge", "voice", None, 0),
        ("c", "text", talk, 0),
        ("d", "text", talk, 1),
        ("e", "voice", talk, 0),
        ("f", "voice", talk, 1),
    ]
    .map(|(id, kind, category, position): (&str, &str, Option<&str>, i64)| Channel {
        id: id.into(),
        name: id.into(),
        kind: kind.into(),
        category_id: category.map(str::to_owned),
        position,
        ..Default::default()
    })
    .to_vec();
    f
}

#[test]
fn a_dragged_channel_lands_where_it_was_dropped() {
    let f = arranged();
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let view = f.view();
    for (dragged, category, above, before) in [
        // Outside every category.
        ("b", None, None, Some("a")),
        ("a", None, Some("b"), None),
        // Within a category, and into one.
        ("d", Some("cat-1"), None, Some("c")),
        ("a", Some("cat-1"), Some("c"), Some("d")),
        ("a", Some("cat-1"), Some("d"), None),
        // The first voice channel lies under the last text channel.
        ("f", Some("cat-1"), Some("d"), Some("e")),
        ("lounge", Some("cat-1"), Some("e"), Some("f")),
        // An empty category, and out of one.
        ("c", Some("cat-2"), None, None),
        ("c", None, Some("a"), Some("b")),
    ] {
        let mut flake = |id: &str| view.channel_id(&mut ids, id);
        let item = json!([{
            "id": flake(dragged),
            "parent_id": category.map(&mut flake),
            "preceding_sibling_id": above.map(&mut flake),
            "lock_permissions": false,
            "position": 0,
        }]);
        let calls = relay_calls(run(
            &f,
            &mut ids,
            "PATCH",
            &format!("/guilds/{g}/channels"),
            item,
        ));
        assert_eq!(
            calls,
            [RelayCall::new(
                Method::Put,
                format!("/api/channels/{dragged}/move"),
                json!({"before_id": before, "category_id": category})
            )],
            "{dragged} into {category:?} under {above:?}"
        );
    }
}

#[test]
fn a_dragged_category_lands_where_it_was_dropped() {
    let f = arranged();
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let view = f.view();
    let talk = view.channel_id(&mut ids, "cat-1");
    let more = view.channel_id(&mut ids, "cat-2");
    let path = format!("/guilds/{g}/channels");
    for (dragged, above, relay, before) in [
        (&more, None, "cat-2", Some("cat-1")),
        (&talk, Some(&more), "cat-1", None),
    ] {
        let item = json!([{"id": dragged, "parent_id": null, "preceding_sibling_id": above}]);
        assert_eq!(
            relay_calls(run(&f, &mut ids, "PATCH", &path, item)),
            [RelayCall::new(
                Method::Put,
                format!("/api/categories/{relay}/move"),
                json!({"before_id": before})
            )]
        );
    }
    // A row that is not where the window says it is moves nothing.
    let item = json!([{"id": view.channel_id(&mut ids, "a"), "parent_id": talk, "preceding_sibling_id": more}]);
    assert_eq!(
        answered(run(&f, &mut ids, "PATCH", &path, item)).status,
        400
    );
}

#[test]
fn a_whole_new_order_places_each_channel_before_the_next() {
    let f = arranged();
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let view = f.view();
    let mut flake = |id: &str| view.channel_id(&mut ids, id);
    let order = json!([
        {"id": flake("d"), "position": 0},
        {"id": flake("c"), "position": 1},
        {"id": flake("b"), "position": 2, "parent_id": null},
    ]);
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/guilds/{g}/channels"),
        order,
    ));
    let bodies: Vec<(&str, &Value)> = calls.iter().map(|c| (c.path.as_str(), &c.body)).collect();
    assert_eq!(
        bodies,
        [
            ("/api/channels/b/move", &json!({"before_id": null, "category_id": null})),
            ("/api/channels/c/move", &json!({"before_id": null, "category_id": "cat-1"})),
            ("/api/channels/d/move", &json!({"before_id": "c", "category_id": "cat-1"})),
        ]
    );
}

#[test]
fn kick_ban_and_unban_set_the_membership_status() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let cy = f.view().user_id(&mut ids, "cy");
    for (method, path, status) in [
        ("DELETE", format!("/guilds/{g}/members/{cy}"), "removed"),
        ("PUT", format!("/guilds/{g}/bans/{cy}"), "banned"),
        ("DELETE", format!("/guilds/{g}/bans/{cy}"), "active"),
    ] {
        let calls = relay_calls(run(
            &f,
            &mut ids,
            method,
            &path,
            json!({"delete_message_seconds": 0}),
        ));
        assert_eq!(
            calls,
            [RelayCall::new(
                Method::Patch,
                "/api/members/cy",
                json!({"status": status})
            )]
        );
    }
}

#[test]
fn member_role_changes_split_into_builtin_and_custom() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let view = f.view();
    let cy = view.user_id(&mut ids, "cy");
    let builtin = view.builtin(&mut ids);
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/guilds/{g}/members/{cy}"),
        json!({"roles": [builtin.moderator]}),
    ));
    assert_eq!(
        calls[0],
        RelayCall::new(
            Method::Patch,
            "/api/members/cy",
            json!({"role": "moderator"})
        )
    );
    assert_eq!(
        calls[1],
        RelayCall::new(
            Method::Put,
            "/api/members/cy/roles",
            json!({"user_id": "cy", "role_ids": []})
        )
    );

    let helpers = view.role_id(&mut ids, "helpers");
    let bo = view.user_id(&mut ids, "bo");
    let add = relay_calls(run(
        &f,
        &mut ids,
        "PUT",
        &format!("/guilds/{g}/members/{bo}/roles/{helpers}"),
        Value::Null,
    ));
    assert_eq!(
        add[0].body,
        json!({"user_id": "bo", "role_ids": ["helpers"]})
    );
    let drop_mod = relay_calls(run(
        &f,
        &mut ids,
        "DELETE",
        &format!("/guilds/{g}/members/{bo}/roles/{}", builtin.moderator),
        Value::Null,
    ));
    assert_eq!(drop_mod[0].body, json!({"role": "member"}));
    let noop = answered(run(
        &f,
        &mut ids,
        "DELETE",
        &format!("/guilds/{g}/members/{bo}/roles/{}", builtin.admin),
        Value::Null,
    ));
    assert_eq!(noop.status, 204);
    let everyone = answered(run(
        &f,
        &mut ids,
        "DELETE",
        &format!("/guilds/{g}/members/{bo}/roles/{g}"),
        Value::Null,
    ));
    assert_eq!(everyone.body["code"], "RELAY_BUILT_IN_ROLE");
}

#[test]
fn timeouts_round_up_to_minutes_and_respect_relays_limit() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let cy = f.view().user_id(&mut ids, "cy");
    let path = format!("/guilds/{g}/members/{cy}");
    let until = model::iso_ms(NOW + 90 * 60_000 + 1);
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &path,
        json!({"communication_disabled_until": until, "timeout_reason": "cool down"}),
    ));
    assert_eq!(
        calls[0],
        RelayCall::new(
            Method::Put,
            "/api/members/cy/timeout",
            json!({"minutes": 91, "reason": "cool down"})
        )
    );
    let too_long = model::iso_ms(NOW + 29 * 86_400_000);
    assert_eq!(
        answered(run(
            &f,
            &mut ids,
            "PATCH",
            &path,
            json!({"communication_disabled_until": too_long})
        ))
        .status,
        400
    );
    let lift = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &path,
        json!({"communication_disabled_until": null}),
    ));
    assert_eq!(
        lift[0],
        RelayCall::new(Method::Delete, "/api/members/cy/timeout", Value::Null)
    );
    let nick = answered(run(&f, &mut ids, "PATCH", &path, json!({"nick": "Cee"})));
    assert_eq!(nick.status, 404);
}

#[test]
fn roles_are_created_edited_and_builtins_are_protected() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let caps = Capabilities::of(&f.bootstrap);
    let wanted = perms::expand(PERMISSION_READ | PERMISSION_INVITES, &caps) | (1u64 << 17);
    let create = relay_calls(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/roles"),
        json!({"name": "DJ", "color": 255, "permissions": wanted.to_string()}),
    ));
    assert_eq!(
        create[0].body,
        json!({"name": "DJ", "color": 255, "position": 6, "permissions": PERMISSION_READ | PERMISSION_INVITES})
    );
    serde_json::from_value::<CommunityRole>(create[0].body.clone()).unwrap();

    let helpers = f.view().role_id(&mut ids, "helpers");
    let edit = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/guilds/{g}/roles/{helpers}"),
        json!({"name": "Helpers+", "hoist": true}),
    ));
    assert_eq!(edit[0].path, "/api/roles/helpers");
    assert_eq!(edit[0].body["name"], "Helpers+");
    assert_eq!(
        edit[0].body["permissions"],
        PERMISSION_READ | PERMISSION_SEND | PERMISSION_MESSAGES
    );

    let builtin = f.view().builtin(&mut ids);
    for role in [g.clone(), builtin.moderator, builtin.admin] {
        let response = answered(run(
            &f,
            &mut ids,
            "PATCH",
            &format!("/guilds/{g}/roles/{role}"),
            json!({"name": "x"}),
        ));
        assert_eq!(response.status, 403);
    }
}

#[test]
fn webhooks_are_refused_in_encrypted_communities() {
    let encrypted = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let general = encrypted.view().channel_id(&mut ids, "general");
    let path = format!("/channels/{general}/webhooks");
    assert_eq!(
        answered(run(&encrypted, &mut ids, "GET", &path, Value::Null)).body,
        json!([])
    );
    let refused = answered(run(
        &encrypted,
        &mut ids,
        "POST",
        &path,
        json!({"name": "CI"}),
    ));
    assert_eq!(
        (refused.status, refused.body["code"].as_str()),
        (403, Some("RELAY_ENCRYPTED_COMMUNITY"))
    );

    let open = Fixture::new(open(bootstrap()));
    let calls = relay_calls(run(&open, &mut ids, "POST", &path, json!({"name": "CI"})));
    assert_eq!(
        calls[0],
        RelayCall::new(
            Method::Post,
            "/api/webhooks",
            json!({"name": "CI", "channel_id": "general"})
        )
    );
}

#[test]
fn webhook_secret_path_is_returned_once_and_hooks_are_edited_by_id() {
    let f = Fixture::new(open(bootstrap()));
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let secret = json!({
        "webhook": {"id": "hook-1", "channel_id": "general", "name": "CI", "user_id": "u", "created_by": "ana", "created_at": "2026-12-11T10:00:00.000Z", "last_used_at": null},
        "token": "t0k3n", "path": "/api/hooks/hook-1/t0k3n",
    });
    let mut reply = respond(&Reply::Webhook, &[Ok(secret)], &mut ids, &view, &caps);
    assert_eq!(reply.body["name"], "CI");
    let (taken_id, path) = super::plan::take_webhook_secret(&mut reply).unwrap();
    assert_eq!(path, "/api/hooks/hook-1/t0k3n");
    assert_eq!(Some(taken_id.as_str()), reply.body["id"].as_str());
    assert!(reply.body.get(super::plan::WEBHOOK_SECRET_FIELD).is_none());
    assert!(!reply.body.to_string().contains("t0k3n"));
    assert_eq!(
        reply.body["channel_id"],
        json!(view.channel_id(&mut ids, "general"))
    );
    let hook = reply.body["id"].as_str().unwrap().to_owned();
    let edit = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/webhooks/{hook}"),
        json!({"name": "Builds"}),
    ));
    assert_eq!(
        edit[0],
        RelayCall::new(
            Method::Patch,
            "/api/webhooks/hook-1",
            json!({"name": "Builds"})
        )
    );
    let renew = relay_calls(run(
        &f,
        &mut ids,
        "POST",
        &format!("/webhooks/{hook}/relay-secret"),
        Value::Null,
    ));
    assert_eq!(
        renew[0],
        RelayCall::new(Method::Post, "/api/webhooks/hook-1/token", Value::Null)
    );
    // A listed webhook never carries a secret.
    let mut listed = respond(
        &Reply::Webhooks { channel: None },
        &[Ok(
            json!([{"id": "hook-1", "channel_id": "general", "name": "CI", "created_by": "ana"}]),
        )],
        &mut ids,
        &view,
        &caps,
    );
    assert!(super::plan::take_webhook_secret(&mut listed).is_none());
}

#[test]
fn invite_limits_only_in_open_communities() {
    let encrypted = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let general = encrypted.view().channel_id(&mut ids, "general");
    let path = format!("/channels/{general}/invites");
    let limited = json!({"max_age": 3600, "max_uses": 5});
    assert_eq!(
        answered(run(&encrypted, &mut ids, "POST", &path, limited.clone())).status,
        400
    );
    let open_f = Fixture::new(open(bootstrap()));
    let general = open_f.view().channel_id(&mut ids, "general");
    let path = format!("/channels/{general}/invites");
    match run(&open_f, &mut ids, "POST", &path, limited) {
        Some(Plan::CreateInvite { limits, .. }) => assert_eq!(limits, Some((5, 3600))),
        other => panic!("expected an invite command, got {other:?}"),
    }
    // Relay has no unlimited, never-expiring or temporary invitations.
    for body in [
        json!({"max_age": 0}),
        json!({"max_uses": 0}),
        json!({"max_age": 31 * 86_400}),
        json!({"temporary": true}),
    ] {
        assert_eq!(
            answered(run(&open_f, &mut ids, "POST", &path, body.clone())).status,
            400,
            "{body}"
        );
    }
    match run(&open_f, &mut ids, "POST", &path, json!({"max_uses": 10})) {
        Some(Plan::CreateInvite { limits, .. }) => assert_eq!(limits, Some((10, 86_400))),
        other => panic!("expected an invite command, got {other:?}"),
    }
}

#[test]
fn invitation_links_stay_in_rust() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let general = f.view().channel_id(&mut ids, "general");
    match run(
        &f,
        &mut ids,
        "POST",
        &format!("/channels/{general}/invites"),
        json!({}),
    ) {
        Some(Plan::CreateInvite {
            server_id,
            channel_id,
            limits: None,
        }) => assert_eq!(
            (server_id.as_str(), channel_id.as_str()),
            ("srv", "general")
        ),
        other => panic!("expected an invite command, got {other:?}"),
    }
    let mut handles = Handles::default();
    let secret = "relay://join?server=https%3A%2F%2Fexample.org&id=x#code=SECRET";
    let handle = handles.register(
        secret.into(),
        Origin::Created {
            server_id: "srv".into(),
        },
    );
    assert!(handle.starts_with("rlh_") && !handle.contains("SECRET"));
    assert_eq!(handles.register(secret.into(), Origin::Pasted), handle);
    assert!(!format!("{handles:?} {:?}", handles.get(&handle).unwrap()).contains("SECRET"));

    let view = f.view();
    let preview = route(
        &request("GET", &format!("/invites/{handle}"), Value::Null),
        &mut ids,
        &[view],
        &mut handles,
    );
    let body = answered(preview).body;
    assert_eq!(body["code"], handle);
    assert_eq!(body["guild"]["name"], "Ana's place");
    assert_eq!(body["relay"]["verifiable"], true);
    assert!(!body.to_string().contains("SECRET"));
    let view = f.view();
    let join = route(
        &request("POST", &format!("/invites/{handle}"), json!({})),
        &mut ids,
        &[view],
        &mut handles,
    );
    assert_eq!(
        join,
        Some(Plan::Join {
            handle: handle.clone()
        })
    );
    let view = f.view();
    let unknown = route(
        &request("GET", "/invites/abc", Value::Null),
        &mut ids,
        &[view],
        &mut handles,
    );
    assert_eq!(answered(unknown).status, 404);
}

#[test]
fn listed_invites_show_no_code_and_revoke_by_their_hash() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let rows = json!([{"id": "hash-1", "expires_at": 1_765_500_000u64, "remaining_uses": 3, "label": "Friday"}]);
    let list = respond(&Reply::Invites, &[Ok(rows)], &mut ids, &view, &caps).body;
    let code = list[0]["code"].as_str().unwrap().to_owned();
    assert!(code.parse::<u64>().is_ok());
    assert_eq!(list[0]["relay"]["label"], "Friday");
    assert_eq!(list[0]["expires_at"], "2025-12-12T00:40:00.000Z");
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "DELETE",
        &format!("/invites/{code}"),
        Value::Null,
    ));
    assert_eq!(
        calls[0],
        RelayCall::new(Method::Delete, "/api/invites/hash-1", Value::Null)
    );
}

#[test]
fn audit_log_maps_actions_and_hides_relay_only_ones() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let entry = |sequence, action: &str, target: &str| AuditEntry {
        sequence,
        actor_id: "ana".into(),
        action: action.into(),
        target_id: target.into(),
        created_at: "2026-12-11T10:00:00.000Z".into(),
    };
    let entries = vec![
        entry(1, "role.created", "helpers"),
        entry(2, "hosting.offered", "x"),
        entry(3, "member.updated", "cy"),
        entry(4, "channel.permissions.updated", "general"),
    ];
    let log = respond(
        &Reply::AuditLog(Default::default()),
        &[Ok(serde_json::to_value(&entries).unwrap())],
        &mut ids,
        &view,
        &caps,
    )
    .body;
    let rows = log["audit_log_entries"].as_array().unwrap();
    let types: Vec<u64> = rows
        .iter()
        .map(|r| r["action_type"].as_u64().unwrap())
        .collect();
    assert_eq!(types, [14, 24, 30]);
    assert_eq!(rows[1]["target_id"], json!(view.user_id(&mut ids, "cy")));
    assert_eq!(rows[0]["user_id"], json!(view.user_id(&mut ids, "ana")));
    assert_eq!(log["users"].as_array().unwrap().len(), 2);

    let filtered = model::audit_log(
        &mut ids,
        &view,
        &entries,
        &model::AuditQuery {
            action_type: Some(30),
            ..Default::default()
        },
    );
    assert_eq!(filtered["audit_log_entries"].as_array().unwrap().len(), 1);
}

#[test]
fn ban_list_comes_from_member_status_and_the_audit_log() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let members = json!([
        {"id": "cy", "username": "cy", "role": "member", "status": "active", "timeout_until_ms": null},
        {"id": "dee", "username": "dee", "role": "member", "status": "banned", "timeout_until_ms": null},
    ]);
    let audit = json!([{"sequence": 9, "actor_id": "bo", "action": "member.updated", "target_id": "dee", "created_at": "2026-12-10T08:00:00.000Z"}]);
    let bans = respond(
        &Reply::Bans,
        &[Ok(members), Ok(audit)],
        &mut ids,
        &view,
        &caps,
    )
    .body;
    assert_eq!(bans.as_array().unwrap().len(), 1);
    assert_eq!(bans[0]["user"]["username"], "dee");
    assert_eq!(bans[0]["moderator_id"], json!(view.user_id(&mut ids, "bo")));
    assert_eq!(bans[0]["banned_at"], "2026-12-10T08:00:00.000Z");
}

#[test]
fn emoji_uploads_strip_data_urls_and_report_each_result() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let plan = run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/emojis/bulk"),
        json!({"emojis": [{"name": "party", "image": "data:image/png;base64,AAA="}, {"name": "x", "image": "AAA="}, {"name": "ok_hand", "image": "BBB="}]}),
    );
    let Some(Plan::Calls {
        calls, mode, reply, ..
    }) = plan
    else {
        panic!("expected calls")
    };
    assert_eq!(mode, Mode::Each);
    assert_eq!(calls.len(), 2, "names Relay refuses are not sent");
    assert_eq!(
        calls[0],
        RelayCall::new(
            Method::Put,
            "/api/assets/emoji/party",
            json!({"image_base64": "AAA="})
        )
    );
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let made = json!({"id": "a-2", "kind": "emoji", "name": "party", "owner_id": "ana", "version": 1, "url": "/api/assets/emoji/party?v=1"});
    let result = respond(
        &reply,
        &[Ok(made), Err("Images can be up to 2 MiB".into())],
        &mut ids,
        &view,
        &caps,
    )
    .body;
    assert_eq!(result["success"][0]["name"], "party");
    assert_eq!(
        result["failed"][0],
        json!({"name": "ok_hand", "error": "Images can be up to 2 MiB"})
    );
}

#[test]
fn emoji_rename_is_one_call_and_delete_uses_the_name() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let wave = model::emojis(&mut ids, &f.view())[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rename = relay_calls(run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/guilds/{g}/emojis/{wave}"),
        json!({"name": "hello"}),
    ));
    assert_eq!(
        rename,
        vec![RelayCall::new(
            Method::Patch,
            "/api/assets/emoji/wave",
            json!({"name": "hello"})
        )]
    );
    let delete = relay_calls(run(
        &f,
        &mut ids,
        "DELETE",
        &format!("/guilds/{g}/emojis/{wave}"),
        Value::Null,
    ));
    assert_eq!(delete[0].path, "/api/assets/emoji/wave");
}

#[test]
fn report_flow_asks_before_sharing_a_message() {
    let encrypted = reports::flow("message", true);
    assert_eq!(encrypted["screens"].as_array().unwrap().len(), 2);
    assert!(encrypted["screens"][1]["subtitle"]
        .as_str()
        .unwrap()
        .contains("end-to-end encrypted"));
    assert_eq!(
        reports::flow("user", true)["screens"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let general = f.view().channel_id(&mut ids, "general");
    let message = Ids::snowflake(&mut ids, Kind::Message, "srv/msg-7", NOW);
    let plan = run(
        &f,
        &mut ids,
        "POST",
        "/reports/flows/message/submissions",
        json!({"revision_hash": reports::REVISION, "channel_id": general, "message_id": message,
               "steps": [{"screen_id": "reason", "option_id": "spam"}, {"screen_id": "share", "option_id": "share"}]}),
    );
    let Some(Plan::Report { server_id, report }) = plan else {
        panic!("expected a report, got {plan:?}")
    };
    assert_eq!(server_id, "srv");
    assert_eq!(report.message_id.as_deref(), Some("msg-7"));
    assert_eq!(report.reason, "Spam or scam");
    assert!(report.share);
    let stale = answered(run(
        &f,
        &mut ids,
        "POST",
        "/reports/flows/user/submissions",
        json!({"revision_hash": "old", "steps": []}),
    ));
    assert_eq!(stale.status, 409);
}

#[test]
fn leaving_and_notification_settings_stay_on_this_pc() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    assert_eq!(
        run(
            &f,
            &mut ids,
            "DELETE",
            &format!("/users/@me/guilds/{g}"),
            Value::Null
        ),
        Some(Plan::Leave {
            server_id: "srv".into()
        })
    );
    let settings = run(
        &f,
        &mut ids,
        "PATCH",
        &format!("/users/@me/guilds/{g}/settings"),
        json!({"muted": true}),
    );
    assert_eq!(
        settings,
        Some(Plan::NotificationSettings {
            server_id: "srv".into(),
            body: json!({"muted": true})
        })
    );
    assert_eq!(
        answered(run(
            &f,
            &mut ids,
            "POST",
            &format!("/guilds/{g}/delete"),
            json!({})
        ))
        .status,
        403
    );
}

// ---- answers ----

#[test]
fn created_role_and_channel_answers_use_snowflakes() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let role = respond(
        &Reply::Role,
        &[Ok(
            json!({"id": "dj", "name": "DJ", "color": 1, "position": 6, "permissions": 1}),
        )],
        &mut ids,
        &view,
        &caps,
    )
    .body;
    assert_eq!(role["id"], json!(view.role_id(&mut ids, "dj")));
    assert_eq!(
        role["permissions"],
        perms::expand(PERMISSION_READ, &caps).to_string()
    );
    let made = respond(
        &Reply::Channel { kind: channel_type::GUILD_FORUM },
        &[Ok(json!({"channel_id": "forum-2", "kind": "forum", "owner_id": "ana", "parent_id": null, "archived": false, "member_ids": [], "name": null}))],
        &mut ids,
        &view,
        &caps,
    )
    .body;
    assert_eq!(made["id"], json!(view.channel_id(&mut ids, "forum-2")));
    assert_eq!(made["type"], channel_type::GUILD_FORUM);
    assert!(!made.to_string().contains("forum-2"));
}

// ---- gateway events ----

#[test]
fn bootstrap_changes_become_fluxer_events() {
    let before = Fixture::new(bootstrap());
    let mut changed = bootstrap();
    changed.roles.push(CommunityRole {
        id: "djs".into(),
        name: "DJs".into(),
        color: 0,
        position: 6,
        permissions: 1,
    });
    changed.channels[0].name = "chat".into();
    changed.channels.retain(|c| c.id != "lounge");
    changed.members.retain(|m| m.id != "cy");
    changed.members[1].role = "member".into();
    changed.protection.level = ProtectionLevel::Open;
    changed.assets.clear();
    let after = Fixture::new(changed);
    let (_d, mut ids) = ids();
    let events = events::diff(&mut ids, &before.view(), &after.view());
    let names: Vec<&str> = events.iter().map(|e| e.event).collect();
    assert_eq!(
        names,
        [
            "GUILD_UPDATE",
            "GUILD_ROLE_CREATE",
            "CHANNEL_UPDATE",
            "CHANNEL_DELETE",
            "GUILD_MEMBER_UPDATE",
            "GUILD_MEMBER_REMOVE",
            "GUILD_EMOJIS_UPDATE",
        ]
    );
    assert_eq!(events[0].data["features"], json!([FEATURE_OPEN]));
    assert_eq!(events[1].data["role"]["name"], "DJs");
    assert_eq!(events[3].data["type"], channel_type::GUILD_VOICE);
    assert_eq!(events[4].data["roles"], json!([]));
    assert_eq!(events[6].data["emojis"], json!([]));
    assert!(events::diff(&mut ids, &after.view(), &after.view()).is_empty());
}

#[test]
fn ready_guild_gets_this_areas_fields() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let cy = view.user_id(&mut ids, "cy");
    let companion = view.channel_id(&mut ids, "lounge-chat");
    let mut guild = json!({"properties": {"id": "x", "name": "kept by foundation", "icon": null}, "members": [{"user": {"id": cy}, "roles": []}], "channels": [{"id": companion, "type": 0}]});
    events::fill_guild(&mut ids, &view, &mut guild);
    assert!(guild["channels"]
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["id"] != json!(companion)));
    assert_eq!(guild["id"], guild["properties"]["id"]);
    assert_eq!(guild["properties"]["name"], "Ana's place");
    assert_eq!(guild["roles"].as_array().unwrap().len(), 4);
    assert_eq!(
        guild["members"][0]["roles"],
        json!([view.role_id(&mut ids, "helpers")])
    );
    // Channels this area does not know are kept; every channel has guild_id.
    let mut with_extra = json!({"properties": {}, "members": [], "channels": [{"id": "77", "type": 0, "name": "kept"}]});
    events::fill_guild(&mut ids, &view, &mut with_extra);
    let channels = with_extra["channels"].as_array().unwrap();
    assert!(channels.iter().any(|c| c["name"] == "kept"));
    assert!(channels.iter().all(|c| c["guild_id"] == with_extra["id"]));
    // @everyone may see the member list (Fluxer bit 54).
    let everyone = perms::parse(&guild["roles"][0]["permissions"]);
    assert_ne!(everyone & fluxer::VIEW_CHANNEL_MEMBERS, 0);
    for key in ["channels", "roles", "emojis"] {
        assert!(guild[key].is_array(), "{key}");
    }
}

#[test]
fn times_round_trip() {
    for ms in [0, 1_765_450_000_123, 951_782_400_000] {
        assert_eq!(parse_iso_ms(&model::iso_ms(ms)), Some(ms));
    }
    assert_eq!(model::iso_ms(951_782_400_000), "2000-02-29T00:00:00.000Z");
    assert_eq!(
        parse_iso_ms("2026-12-11T12:00:00+01:00"),
        parse_iso_ms("2026-12-11T11:00:00Z")
    );
    assert_eq!(parse_iso_ms("not a time"), None);
}

#[test]
fn invitations_always_name_a_landing_channel() {
    // Fluxer's invite list reads `invite.channel.id` without a null check.
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let view = f.view();
    let general = view.channel_id(&mut ids, "general");
    let landing = model::landing_channel(&mut ids, &view, None);
    assert_eq!(landing["id"], json!(general));
    assert_eq!(landing["type"], json!(model::channel_type::GUILD_TEXT));
    let forum = model::landing_channel(&mut ids, &view, Some("forum-1"));
    assert_eq!(forum["type"], json!(model::channel_type::GUILD_FORUM));
    // A voice companion is not a place to land.
    let companion = model::landing_channel(&mut ids, &view, Some("lounge-chat"));
    assert_eq!(companion["id"], json!(general));
    let pasted = routes::handle_invite("rlh_00", None, None);
    assert_eq!(pasted["channel"]["id"], json!("0"));
}

#[test]
fn members_page_lists_searches_and_pages() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let mut search = |body: Value| {
        let path = format!("/guilds/{g}/members-search");
        answered(run(&f, &mut ids, "POST", &path, body)).body
    };
    let names = |list: &Value| -> Vec<String> {
        let rows = list["members"].as_array().unwrap();
        rows.iter()
            .map(|row| row["username"].as_str().unwrap().to_owned())
            .collect()
    };
    let all = search(json!({"limit": 25, "offset": 0}));
    assert_eq!(names(&all), ["ana", "bo", "cy"]);
    // Fluxer's table reads these without a check.
    let row = &all["members"][0];
    assert!(row["supplemental"].is_object());
    assert!(row["user_id"].is_string() && row["role_ids"].is_array());
    assert_eq!(all["indexing"], false);
    let second = search(json!({"limit": 2, "offset": 2}));
    assert_eq!(names(&second), ["cy"]);
    assert_eq!(second["total_result_count"], 3);
    assert_eq!(names(&search(json!({"query": "BO"}))), ["bo"]);
    let role = all["members"][0]["role_ids"][0].clone();
    assert_eq!(names(&search(json!({"role_ids": [role]}))), ["ana"]);
}

#[test]
fn members_who_may_write_may_write_in_threads() {
    let caps = Capabilities::of(&bootstrap());
    let threads = fluxer::CREATE_PUBLIC_THREADS | fluxer::SEND_MESSAGES_IN_THREADS;
    let member = perms::expand(PERMISSION_READ | PERMISSION_SEND, &caps);
    assert_eq!(member & threads, threads);
    assert_eq!(member & fluxer::MANAGE_THREADS, 0);
    assert_eq!(perms::expand(PERMISSION_READ, &caps) & threads, 0);
    // Whoever manages the channels manages the threads in them.
    let manager = perms::expand(PERMISSION_CHANNELS, &caps);
    assert_ne!(manager & fluxer::MANAGE_THREADS, 0);
}

#[test]
fn page_admin_permissions_match_expand() {
    // ui/fluxer/relay/guild_admin/RelayGuildAdmin.ts lists what ADMINISTRATOR
    // stands for in Fluxer's checks; it must be Relay's full set.
    let ts = include_str!("../../../../ui/fluxer/relay/guild_admin/RelayGuildAdmin.ts");
    let list = ts
        .split("// relay-permissions-begin")
        .nth(1)
        .and_then(|rest| rest.split("// relay-permissions-end").next())
        .expect("permission markers");
    let names = [
        ("VIEW_CHANNEL", fluxer::VIEW_CHANNEL),
        ("READ_MESSAGE_HISTORY", fluxer::READ_MESSAGE_HISTORY),
        ("VIEW_CHANNEL_MEMBERS", fluxer::VIEW_CHANNEL_MEMBERS),
        ("SEND_MESSAGES", fluxer::SEND_MESSAGES),
        ("ADD_REACTIONS", fluxer::ADD_REACTIONS),
        ("ATTACH_FILES", fluxer::ATTACH_FILES),
        ("USE_EXTERNAL_EMOJIS", fluxer::USE_EXTERNAL_EMOJIS),
        ("USE_EXTERNAL_STICKERS", fluxer::USE_EXTERNAL_STICKERS),
        ("SEND_POLLS", fluxer::SEND_POLLS),
        ("CREATE_PUBLIC_THREADS", fluxer::CREATE_PUBLIC_THREADS),
        ("SEND_MESSAGES_IN_THREADS", fluxer::SEND_MESSAGES_IN_THREADS),
        ("MANAGE_THREADS", fluxer::MANAGE_THREADS),
        ("CONNECT", fluxer::CONNECT),
        ("SPEAK", fluxer::SPEAK),
        ("USE_VAD", fluxer::USE_VAD),
        ("REQUEST_TO_SPEAK", fluxer::REQUEST_TO_SPEAK),
        ("STREAM", fluxer::STREAM),
        ("MANAGE_CHANNELS", fluxer::MANAGE_CHANNELS),
        ("MANAGE_EXPRESSIONS", fluxer::MANAGE_EXPRESSIONS),
        ("CREATE_EXPRESSIONS", fluxer::CREATE_EXPRESSIONS),
        ("MANAGE_MESSAGES", fluxer::MANAGE_MESSAGES),
        ("PIN_MESSAGES", fluxer::PIN_MESSAGES),
        ("BYPASS_SLOWMODE", fluxer::BYPASS_SLOWMODE),
        ("KICK_MEMBERS", fluxer::KICK_MEMBERS),
        ("BAN_MEMBERS", fluxer::BAN_MEMBERS),
        ("MODERATE_MEMBERS", fluxer::MODERATE_MEMBERS),
        ("VIEW_AUDIT_LOG", fluxer::VIEW_AUDIT_LOG),
        ("CREATE_INSTANT_INVITE", fluxer::CREATE_INSTANT_INVITE),
        ("MANAGE_ROLES", fluxer::MANAGE_ROLES),
        ("ADMINISTRATOR", fluxer::ADMINISTRATOR),
        ("MANAGE_GUILD", fluxer::MANAGE_GUILD),
    ];
    let mut page = 0u64;
    for line in list.lines().map(str::trim) {
        let Some(name) = line
            .strip_prefix("Permissions.")
            .or_else(|| line.strip_prefix("ThreadPermissionFlags."))
            .map(|rest| rest.trim_end_matches(','))
        else {
            continue;
        };
        let bit = names
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("unknown permission {name}"))
            .1;
        page |= bit;
    }
    let encrypted = Capabilities::of(&bootstrap());
    assert_eq!(page, perms::expand(PERMISSION_ALL, &encrypted));
}

#[test]
fn report_queue_names_people_and_resolves_by_id() {
    let f = Fixture::new(bootstrap());
    let (_d, mut ids) = ids();
    let g = guild(&f, &mut ids);
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "GET",
        &format!("/guilds/{g}/relay-reports"),
        Value::Null,
    ));
    assert_eq!(
        calls,
        vec![RelayCall::new(Method::Get, "/api/reports", Value::Null)]
    );
    let view = f.view();
    let caps = Capabilities::of(&f.bootstrap);
    let rows = json!([{
        "id": "r1", "reporter_id": "bo", "reported_id": "gone", "reason": "spam",
        "evidence": "", "created_at": "2026-12-11T10:00:00Z", "resolved": false,
        "message_id": "m1", "channel_id": "general",
    }]);
    let list = respond(&Reply::Reports, &[Ok(rows)], &mut ids, &view, &caps).body;
    assert_eq!(list[0]["reporter"]["username"], "bo");
    assert_eq!(list[0]["reported"]["username"], "Former member");
    assert_eq!(list[0]["channel_name"], "general");
    assert_eq!(list[0]["about_message"], true);
    let calls = relay_calls(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/relay-reports/r1/resolve"),
        Value::Null,
    ));
    assert_eq!(
        calls,
        vec![RelayCall::new(Method::Put, "/api/reports/r1", Value::Null)]
    );
    let bad = answered(run(
        &f,
        &mut ids,
        "POST",
        &format!("/guilds/{g}/relay-reports/..%2F/resolve"),
        Value::Null,
    ));
    assert_eq!(bad.status, 400);
}
