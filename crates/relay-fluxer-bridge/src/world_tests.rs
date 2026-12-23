use super::*;
use crate::ids::IdMap;

fn bootstrap() -> Bootstrap {
    serde_json::from_value(json!({
        "server_name": "Fallback name",
        "server_id": "srv",
        "server_presentation": {"name": "Relay test", "description": "", "accent": 1},
        "user": {"id": "u1", "username": "benjamin", "role": "admin", "profile": {"display_name": "Benjamin"}},
        "members": [
            {"id": "u1", "username": "benjamin", "role": "admin", "profile": {"display_name": "Benjamin"}},
            {"id": "u2", "username": "alice", "role": "member"}
        ],
        "channels": [
            {"id": "c2", "name": "random", "kind": "text", "topic": "", "position": 2},
            {"id": "c1", "name": "general", "kind": "text", "topic": "Talk", "position": 1},
            {"id": "v1", "name": "Voice", "kind": "voice", "topic": "", "position": 3},
            {"id": "t1", "name": "a thread", "kind": "thread", "topic": "", "position": 4}
        ],
        "roles": [{"id": "r1", "name": "Helpers", "color": 255, "position": 5, "permissions": 0}],
        "member_roles": [{"user_id": "u2", "role_ids": ["r1"]}],
        "voice_members": []
    }))
    .unwrap()
}

fn scope() -> Scope<'static> {
    Scope {
        server_id: "srv",
        own_user_id: "u1",
        now_ms: 1_765_454_400_000,
    }
}

fn map() -> (tempfile::TempDir, IdMap) {
    let dir = tempfile::tempdir().unwrap();
    let map = IdMap::open(dir.path()).unwrap();
    (dir, map)
}

#[test]
fn ready_lists_the_community_as_a_guild_with_its_channels() {
    let (_dir, mut ids) = map();
    let guild = guild(&scope(), &mut ids, &bootstrap());
    assert_eq!(guild["id"], guild["properties"]["id"]);
    assert_eq!(guild["properties"]["name"], "Relay test");
    let names: Vec<&str> = guild["channels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|channel| channel["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["general", "random", "Voice"]);
    assert_eq!(guild["channels"][0]["type"], 0);
    assert_eq!(guild["channels"][0]["topic"], "Talk");
    assert_eq!(guild["channels"][1]["topic"], Value::Null);
    assert_eq!(guild["channels"][2]["type"], 2);
    for key in ["channels", "roles", "members", "emojis"] {
        assert!(guild[key].is_array(), "{key}");
    }
    assert_eq!(guild["member_count"], 2);
}

#[test]
fn a_group_of_friends_is_listed_once_and_a_communitys_own_group_stays_in_it() {
    let (_dir, mut ids) = map();
    let mut data = bootstrap();
    data.channels.push(Channel {
        id: "g1".into(),
        name: "Weekend".into(),
        kind: "text".into(),
        ..Default::default()
    });
    data.conversations.push(relay_protocol::ConversationInfo {
        channel_id: "g1".into(),
        kind: "group".into(),
        owner_id: "u1".into(),
        member_ids: vec!["u1".into(), "u2".into()],
        ..Default::default()
    });
    let mut listed = |data: &Bootstrap| {
        guild(&scope(), &mut ids, data)["channels"]
            .as_array()
            .unwrap()
            .iter()
            .any(|channel| channel["name"] == "Weekend")
    };
    assert!(listed(&data));
    // The Friends service: the group is among the private channels.
    data.capabilities.push(crate::people::FRIENDS_SERVICE.into());
    assert!(!listed(&data));
}

#[test]
fn the_room_of_a_private_call_is_no_channel_of_the_community() {
    let (_dir, mut ids) = map();
    let mut data = bootstrap();
    for (id, kind, voice_parent_id) in [
        ("pair", "text", None),
        ("pair-call", "voice", None),
        ("pair-chat", "text", Some("pair-call".to_owned())),
    ] {
        data.channels.push(Channel {
            id: id.into(),
            name: "benjamin + alice".into(),
            kind: kind.into(),
            voice_parent_id,
            ..Channel::default()
        });
    }
    data.conversations = serde_json::from_value(json!([
        {"channel_id": "pair", "kind": "group", "owner_id": "u1", "parent_id": null, "archived": false, "member_ids": ["u1", "u2"]},
        {"channel_id": "pair-call", "kind": "group_voice", "owner_id": "u1", "parent_id": "pair", "archived": false, "member_ids": []}
    ]))
    .unwrap();
    let guild = guild(&scope(), &mut ids, &data);
    assert_eq!(guild["channels"].as_array().unwrap().len(), 3);
}

#[test]
fn the_everyone_role_has_the_guilds_id_and_lets_people_read() {
    let (_dir, mut ids) = map();
    let guild = guild(&scope(), &mut ids, &bootstrap());
    let everyone = &guild["roles"][0];
    assert_eq!(everyone["id"], guild["id"]);
    let bits: u64 = everyone["permissions"].as_str().unwrap().parse().unwrap();
    assert_ne!(bits & VIEW_CHANNEL, 0);
    assert_ne!(bits & READ_MESSAGE_HISTORY, 0);
    assert_eq!(guild["roles"][1]["name"], "Helpers");
}

#[test]
fn members_carry_roles_and_names() {
    let (_dir, mut ids) = map();
    let guild = guild(&scope(), &mut ids, &bootstrap());
    let alice = &guild["members"][1];
    assert_eq!(alice["user"]["username"], "alice");
    assert_eq!(alice["user"]["global_name"], Value::Null);
    assert_eq!(alice["roles"][0], guild["roles"][1]["id"]);
    assert_eq!(guild["members"][0]["user"]["global_name"], "Benjamin");
    assert!(guild["members"][0]["roles"].as_array().unwrap().is_empty());
    assert!(alice["joined_at"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn the_admin_is_the_owner_and_own_user_matches_the_member_entry() {
    let (_dir, mut ids) = map();
    let data = bootstrap();
    let guild = guild(&scope(), &mut ids, &data);
    let own = own_user(&scope(), &mut ids, &data.user);
    assert_eq!(guild["properties"]["owner_id"], own["id"]);
    assert_eq!(guild["members"][0]["user"]["id"], own["id"]);
    assert_eq!(own["required_actions"], json!([]));
    let ready = ready("session", own.clone(), vec![guild]);
    assert_eq!(ready["user"]["id"], own["id"]);
    assert_eq!(ready["guilds"].as_array().unwrap().len(), 1);
}

#[test]
fn the_same_person_on_two_servers_is_one_user_only_when_it_is_the_signed_in_user() {
    let (_dir, mut ids) = map();
    let here = scope();
    let there = Scope {
        server_id: "other",
        own_user_id: "u9",
        now_ms: here.now_ms,
    };
    assert_eq!(here.user_id(&mut ids, "u1"), there.user_id(&mut ids, "u9"));
    assert_ne!(here.user_id(&mut ids, "u2"), there.user_id(&mut ids, "u2"));
    assert_ne!(
        here.channel_id(&mut ids, "c1"),
        there.channel_id(&mut ids, "c1")
    );
    assert_ne!(here.guild_id(&mut ids), there.guild_id(&mut ids));
}

fn relay_message(id: &str, created_at: &str) -> Message {
    serde_json::from_value(json!({
        "id": id,
        "channel_id": "c1",
        "recipient_id": null,
        "author": {"id": "u2", "username": "alice", "role": "member"},
        "content": "ciphertext",
        "created_at": created_at,
        "client_id": "nonce-1"
    }))
    .unwrap()
}

#[test]
fn a_message_keeps_its_time_and_gets_the_shown_text() {
    let (_dir, mut ids) = map();
    let shown = message(
        &scope(),
        &mut ids,
        &relay_message("m1", "2026-12-11T12:00:00.250Z"),
        "hello",
    )
    .unwrap();
    assert_eq!(shown["content"], "hello");
    assert_eq!(shown["timestamp"], "2026-12-11T12:00:00.250Z");
    assert_eq!(shown["nonce"], "nonce-1");
    assert_eq!(shown["author"]["username"], "alice");
    assert_eq!(shown["channel_id"], scope().channel_id(&mut ids, "c1"));
    let id: u64 = shown["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(
        (id >> crate::ids::TIMESTAMP_SHIFT) + crate::ids::EPOCH_MS,
        ms_from_rfc3339("2026-12-11T12:00:00.250Z").unwrap()
    );
}

#[test]
fn an_undecryptable_message_is_a_placeholder_in_place() {
    let (_dir, mut ids) = map();
    let before = message(
        &scope(),
        &mut ids,
        &relay_message("m1", "2026-12-11T12:00:00Z"),
        "one",
    )
    .unwrap();
    let hidden = message(
        &scope(),
        &mut ids,
        &relay_message("m2", "2026-12-11T12:00:01Z"),
        "This message could not be decrypted on this PC.",
    )
    .unwrap();
    let after = message(
        &scope(),
        &mut ids,
        &relay_message("m3", "2026-12-11T12:00:02Z"),
        "three",
    )
    .unwrap();
    let number = |value: &Value| value["id"].as_str().unwrap().parse::<u64>().unwrap();
    assert!(number(&before) < number(&hidden) && number(&hidden) < number(&after));
    assert!(hidden["content"]
        .as_str()
        .unwrap()
        .contains("could not be decrypted"));
}

#[test]
fn a_message_with_a_broken_time_or_no_channel_does_not_panic() {
    let (_dir, mut ids) = map();
    let shown = message(&scope(), &mut ids, &relay_message("m1", "yesterday"), "x").unwrap();
    assert_eq!(shown["timestamp"], iso_from_ms(scope().now_ms));
    let mut direct = relay_message("m2", "2026-12-11T12:00:00Z");
    direct.channel_id = None;
    assert!(message(&scope(), &mut ids, &direct, "x").is_none());
}

#[test]
fn the_member_list_groups_online_and_offline_with_header_rows() {
    let (_dir, mut ids) = map();
    let data = bootstrap();
    let channel = scope().channel_id(&mut ids, "c1");
    let list = member_list(&scope(), &mut ids, &data, &channel, (0, 99), &|id| {
        id == "u1"
    });
    assert_eq!(list["channel_id"], channel.as_str());
    assert_eq!(list["id"], "everyone");
    assert!(list.get("version").is_none());
    assert_eq!(list["online_count"], 1);
    let items = list["ops"][0]["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0]["group"]["id"], "online");
    assert_eq!(items[1]["member"]["user"]["username"], "benjamin");
    assert_eq!(items[1]["member"]["presence"]["status"], "online");
    assert_eq!(items[2]["group"]["id"], "offline");
    assert_eq!(items[3]["member"]["user"]["username"], "alice");
    let everyone_online = member_list(&scope(), &mut ids, &data, &channel, (0, 99), &|_| true);
    assert_eq!(everyone_online["groups"].as_array().unwrap().len(), 1);
    let window = member_list(&scope(), &mut ids, &data, &channel, (1, 2), &|id| {
        id == "u1"
    });
    assert_eq!(window["ops"][0]["items"].as_array().unwrap().len(), 2);
    let beyond = member_list(&scope(), &mut ids, &data, &channel, (50, 99), &|_| true);
    assert!(beyond["ops"][0]["items"].as_array().unwrap().is_empty());
}

#[test]
fn times_round_trip_and_bad_times_are_refused() {
    for text in [
        "1970-01-01T00:00:00.000Z",
        "2000-02-29T23:59:59.999Z",
        "2026-12-11T12:00:00.250Z",
        "2100-03-01T00:00:00.000Z",
    ] {
        assert_eq!(iso_from_ms(ms_from_rfc3339(text).unwrap()), text);
    }
    assert_eq!(
        ms_from_rfc3339("2026-12-11T13:00:00+01:00"),
        ms_from_rfc3339("2026-12-11T12:00:00Z")
    );
    assert_eq!(
        ms_from_rfc3339("2026-12-11T12:00:00.123456789Z"),
        ms_from_rfc3339("2026-12-11T12:00:00.123Z")
    );
    for bad in [
        "",
        "2026-12-11",
        "2026-13-11T12:00:00Z",
        "2026-12-11T12:00:00",
        "2026-12-11T12:00:00.Z",
        "1969-12-31T23:59:59Z",
        "20261211T120000Zxxxxx",
    ] {
        assert_eq!(ms_from_rfc3339(bad), None, "{bad}");
    }
}

#[test]
fn every_channel_names_its_guild_so_guild_sync_keeps_permissions() {
    let (_dir, mut ids) = map();
    let guild = guild(&scope(), &mut ids, &bootstrap());
    for channel in guild["channels"].as_array().unwrap() {
        assert_eq!(channel["guild_id"], guild["id"]);
    }
}

#[test]
fn everyone_may_see_the_member_list() {
    let (_dir, mut ids) = map();
    let guild = guild(&scope(), &mut ids, &bootstrap());
    let bits: u64 = guild["roles"][0]["permissions"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(bits & (1 << 54), 1 << 54);
}
