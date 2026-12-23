// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the present user may do, from what a server sends at the start.

use base::wire::{self, Overwrite};
use base::{Id, Permissions as P};
use state::permissions::permission::On;
use state::permissions::permission_utils::{compute_permissions, use_role_hierarchy, Role};
use state::{channels, guild_members, guilds, permission, thread_guilds, users, Channel};

fn begin() {
    let me: wire::User = serde_json::from_str(r#"{"id":"1","username":"me"}"#).unwrap();
    host::session::session().pretend(Id(1), "token");
    users().handle_gateway_ready(&host::session::session().account_key().unwrap(), &me, false);
    let guilds_sent: Vec<wire::GuildReady> = serde_json::from_value(serde_json::json!([
        {
            "id": "10",
            "properties": {"id": "10", "name": "Ten", "owner_id": "2", "features": ["RELAY_OPEN"], "mfa_level": 1},
            "threads": [],
            "roles": [
                {"id": "10", "permissions": P::VIEW_CHANNEL},
                {"id": "11", "position": 2, "permissions": P::SEND_MESSAGES | P::KICK_MEMBERS},
                {"id": "12", "position": 1, "permissions": "0"},
                {"id": "13", "position": 3, "permissions": "0"},
            ],
            "members": [
                {"user": {"id": "1", "username": "me"}, "roles": ["11"], "joined_at": "2024-01-01T00:00:00.000Z"},
                {"user": {"id": "3", "username": "low"}, "roles": ["12"], "joined_at": "2024-01-01T00:00:00.000Z"},
                {"user": {"id": "4", "username": "high"}, "roles": ["13"], "joined_at": "2024-01-01T00:00:00.000Z"},
            ],
        },
        {"id": "20", "properties": {"id": "20", "name": "Mine", "owner_id": "1"}, "roles": []},
    ]))
    .unwrap();
    guilds().handle_gateway_ready(&guilds_sent);
    thread_guilds().handle_gateway_ready(&guilds_sent);
    guild_members().handle_gateway_ready(&guilds_sent, false);
    permission().handle_gateway_ready();
}

#[test]
fn roles_rules_and_ranks() {
    begin();
    let ten = On::Guild(Id(10));
    assert!(permission().can(P::SEND_MESSAGES | P::VIEW_CHANNEL, ten));
    assert!(!permission().can(P::KICK_MEMBERS, ten), "the community asks for a second factor");
    assert!(permission().can(P::ADMINISTRATOR, On::Guild(Id(20))));
    assert!(!permission().can(P::VIEW_CHANNEL, On::either(None, Some(Id(99)))));

    let guild = guilds().get_guild(Id(10)).unwrap();
    let elevated = compute_permissions(Id(1), &guild, None, None, false);
    assert!(elevated.has(P::KICK_MEMBERS));
    let channel: wire::Channel = serde_json::from_value(serde_json::json!({
        "id": "30", "type": 0, "guild_id": "10",
        "permission_overwrites": [{"id": "10", "type": 0, "allow": "0", "deny": P::SEND_MESSAGES}],
    }))
    .unwrap();
    let channel = Channel::new(&channel);
    let may = |rules: Option<&[Overwrite]>, roles: Option<&[Role]>| compute_permissions(Id(1), &channel, rules, roles, true);
    assert_eq!(may(None, None), P::VIEW_CHANNEL);
    // What an editor shows before saving goes over what is saved.
    let rule = Overwrite { id: Id(10), r#type: 0, allow: P::CONNECT, deny: P::NONE };
    assert_eq!(may(Some(&[rule]), None), P::VIEW_CHANNEL | P::SEND_MESSAGES | P::CONNECT);
    let role = Role { id: Id(11), permissions: P::SPEAK, position: 2 };
    assert_eq!(may(None, Some(&[role])), P::VIEW_CHANNEL | P::SPEAK);

    let hierarchy = use_role_hierarchy(Some(&guild));
    assert!(hierarchy.can_manage_target(Id(3)) && !hierarchy.can_manage_target(Id(4)));
    assert!(!hierarchy.can_manage_target(Id(2)) && !hierarchy.can_manage_target(Id(77)), "the owner, and nobody it knows");
}

#[test]
fn channels_and_threads_follow() {
    begin();
    let channel = |json: serde_json::Value| -> wire::Channel { serde_json::from_value(json).unwrap() };
    let sent = [
        channel(serde_json::json!({"id": "30", "type": 0, "guild_id": "10"})),
        channel(serde_json::json!({"id": "40", "type": 1, "recipients": [{"id": "3"}]})),
    ];
    channels().handle_gateway_ready(&sent.iter().collect::<Vec<_>>());
    channels().upsert_thread(&channel(serde_json::json!({"id": "31", "type": 11, "guild_id": "10", "parent_id": "30"})));
    permission().handle_gateway_ready();
    let may = |id| permission().get_channel_permissions(Id(id));
    assert_eq!(may(30), Some(P::VIEW_CHANNEL | P::SEND_MESSAGES));
    assert_eq!(may(31), Some(P::VIEW_CHANNEL), "to write in threads is a permission of its own");
    assert_eq!(may(40), Some(P::NONE));
    let version = permission().version();
    permission().handle_gateway_ready();
    assert_eq!(permission().version(), version, "nothing changed, nobody is told");

    let role = |permissions: P| serde_json::json!({"guild_id": "10", "role": {"id": "11", "position": 2, "permissions": permissions}});
    guilds().handle_guild_role_update(&serde_json::from_value(role(P::SEND_MESSAGES_IN_THREADS)).unwrap());
    permission().handle_guild_role(Id(10));
    assert_eq!(may(30), Some(P::VIEW_CHANNEL | P::SEND_MESSAGES_IN_THREADS));
    assert_eq!(may(31), Some(P::VIEW_CHANNEL | P::SEND_MESSAGES_IN_THREADS | P::SEND_MESSAGES));
    permission().handle_channel_delete(Id(30), Some(Id(10)));
    assert_eq!(may(30), None);
}
