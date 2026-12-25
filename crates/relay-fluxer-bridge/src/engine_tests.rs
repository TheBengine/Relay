use super::*;
use serde_json::json;

const NOW: u64 = 1_765_454_400_000;

fn bootstrap(server_id: &str, name: &str) -> Bootstrap {
    serde_json::from_value(json!({
        "server_name": name,
        "server_id": server_id,
        "server_presentation": {"name": name, "description": "", "accent": 1},
        "user": {"id": "u1", "username": "benjamin", "role": "admin", "profile": {"display_name": "Benjamin"}},
        "members": [
            {"id": "u1", "username": "benjamin", "role": "admin", "profile": {"display_name": "Benjamin"}},
            {"id": "u2", "username": "alice", "role": "member"}
        ],
        "channels": [{"id": "c1", "name": "general", "kind": "text", "topic": "", "position": 1}],
        "roles": [],
        "member_roles": [],
        "voice_members": []
    }))
    .unwrap()
}

fn engine() -> (tempfile::TempDir, Engine) {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::new(IdMap::open(dir.path()).unwrap());
    (dir, engine)
}

fn everyone_online(_: &str, _: &str) -> bool {
    true
}

fn frames(effects: &[Effect]) -> Vec<Value> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Frame { text, .. } => Some(serde_json::from_str(text).unwrap()),
            _ => None,
        })
        .collect()
}

/// Opens a connection and takes it through IDENTIFY and READY.
fn identified(engine: &mut Engine, conn: Conn) {
    engine.open(conn).unwrap();
    let asked = engine.text(
        conn,
        r#"{"op":2,"d":{"token":"t","flags":30}}"#,
        NOW,
        &everyone_online,
    );
    assert_eq!(
        asked,
        [Asked::Identify {
            conn,
            token: "t".into()
        }]
    );
    let ready = engine.build_ready("s", NOW).unwrap();
    engine.ready(conn, ready);
}

#[test]
fn a_new_connection_gets_hello_first() {
    let (_dir, mut engine) = engine();
    engine.open(1).unwrap();
    let sent = frames(&engine.take_effects());
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["op"], 10);
}

#[test]
fn ready_cannot_be_built_before_a_server_is_signed_in() {
    let (_dir, mut engine) = engine();
    assert!(engine.build_ready("s", NOW).is_none());
    assert!(engine.own_user(NOW).is_none());
}

#[test]
fn ready_lists_every_signed_in_server_and_one_own_user() {
    let (_dir, mut engine) = engine();
    assert!(engine.set_server(bootstrap("srv-a", "Alpha")));
    assert!(engine.set_server(bootstrap("srv-b", "Beta")));
    assert!(!engine.set_server(bootstrap("srv-a", "Alpha renamed")));
    identified(&mut engine, 1);
    let sent = frames(&engine.take_effects());
    let ready = sent.iter().find(|frame| frame["t"] == "READY").unwrap();
    let names: Vec<&str> = ready["d"]["guilds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|guild| guild["properties"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Alpha renamed", "Beta"]);
    assert_eq!(
        ready["d"]["user"]["id"],
        engine.own_user(NOW).unwrap()["id"]
    );
}

#[test]
fn events_reach_only_connections_that_had_ready() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    engine.open(2).unwrap();
    engine.take_effects();
    engine.dispatch(&Dispatch {
        event: "TYPING_START",
        data: json!({}),
    });
    let effects = engine.take_effects();
    assert_eq!(effects.len(), 1);
    assert!(matches!(effects[0], Effect::Frame { conn: 1, .. }));
}

#[test]
fn a_guild_sync_request_comes_back_for_the_area_hooks() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    engine.take_effects();
    let guild = engine.guild("srv", NOW).unwrap();
    let guild_id = guild["id"].as_str().unwrap().to_owned();
    let channel_id = guild["channels"][0]["id"].as_str().unwrap().to_owned();
    let frame = json!({"op": 14, "d": {"subscriptions": {guild_id.clone(): {
        "sync": true, "member_list_channels": {channel_id: [[0, 99]]}
    }}}});
    let asked = engine.text(1, &frame.to_string(), NOW, &everyone_online);
    assert_eq!(asked.len(), 1);
    match &asked[0] {
        Asked::GuildSync {
            conn,
            server_id,
            guild,
        } => {
            assert_eq!(*conn, 1);
            assert_eq!(server_id, "srv");
            assert_eq!(guild["id"], guild_id);
        }
        other => panic!("unexpected {other:?}"),
    }
    let sent = frames(&engine.take_effects());
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["t"], "GUILD_MEMBER_LIST_UPDATE");
    assert!(engine.server_of_guild(&guild_id).is_some());
}

#[test]
fn other_opcodes_are_offered_to_the_areas() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    let asked = engine.text(
        1,
        r#"{"op":4,"d":{"channel_id":null}}"#,
        NOW,
        &everyone_online,
    );
    assert_eq!(
        asked,
        [Asked::Op {
            conn: 1,
            op: 4,
            data: json!({"channel_id": null})
        }]
    );
}

#[test]
fn a_rejected_token_closes_with_the_sign_out_code_and_forgets_the_connection() {
    let (_dir, mut engine) = engine();
    engine.open(1).unwrap();
    engine.text(1, r#"{"op":2,"d":{"token":"bad"}}"#, NOW, &everyone_online);
    engine.take_effects();
    engine.reject(1);
    let effects = engine.take_effects();
    assert!(matches!(
        effects[0],
        Effect::Close {
            conn: 1,
            code: 4004,
            ..
        }
    ));
    assert_eq!(engine.connections().count(), 0);
}

#[test]
fn bytes_that_cannot_be_decoded_make_the_client_reconnect() {
    let (_dir, mut engine) = engine();
    engine.open(1).unwrap();
    engine.take_effects();
    engine.binary(1, b"not zstd at all", NOW, &everyone_online);
    let effects = engine.take_effects();
    assert!(matches!(
        effects[0],
        Effect::Close {
            conn: 1,
            code: 4000,
            ..
        }
    ));
}

#[test]
fn losing_the_server_asks_every_connection_to_reconnect() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    identified(&mut engine, 2);
    engine.take_effects();
    engine.server_lost();
    let closes = engine
        .take_effects()
        .iter()
        .filter(|effect| matches!(effect, Effect::Close { code: 4000, .. }))
        .count();
    assert_eq!(closes, 2);
}

#[test]
fn a_ticket_is_answered_once() {
    let (_dir, mut engine) = engine();
    let ticket = engine.defer(NOW);
    engine.complete(ticket, Response::no_content());
    engine.complete(ticket, Response::ok(json!({})));
    let effects = engine.take_effects();
    assert_eq!(
        effects,
        [Effect::Answer {
            ticket,
            response: Response::no_content()
        }]
    );
}

#[test]
fn a_ticket_nobody_answers_gets_504_after_thirty_seconds() {
    let (_dir, mut engine) = engine();
    let early = engine.defer(NOW);
    let late = engine.defer(NOW + 10_000);
    assert_eq!(engine.expire(NOW + 29_999), Some(NOW + 30_000));
    assert!(engine.take_effects().is_empty());
    assert_eq!(engine.expire(NOW + 30_000), Some(NOW + 40_000));
    let effects = engine.take_effects();
    assert_eq!(effects.len(), 1);
    match &effects[0] {
        Effect::Answer { ticket, response } => {
            assert_eq!(*ticket, early);
            assert_eq!(response.status, 504);
        }
        other => panic!("unexpected {other:?}"),
    }
    engine.complete(early, Response::no_content());
    assert!(engine.take_effects().is_empty());
    engine.complete(late, Response::no_content());
    assert_eq!(engine.take_effects().len(), 1);
    assert_eq!(engine.expire(NOW + 60_000), None);
}

#[test]
fn removing_a_server_takes_it_out_of_the_next_ready() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv-a", "Alpha"));
    engine.set_server(bootstrap("srv-b", "Beta"));
    assert!(engine.remove_server("srv-a").is_some());
    assert!(engine.remove_server("srv-a").is_none());
    let ready = engine.build_ready("s", NOW).unwrap();
    assert_eq!(ready["guilds"].as_array().unwrap().len(), 1);
}

#[test]
fn guild_counts_are_answered_for_known_guilds_only() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    engine.take_effects();
    let guild_id = engine.guild("srv", NOW).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let frame = json!({"op": 15, "d": {"guild_ids": [guild_id.clone(), "12345"]}});
    let asked = engine.text(1, &frame.to_string(), NOW, &|_, user| user == "u1");
    assert!(asked.is_empty());
    let sent = frames(&engine.take_effects());
    assert_eq!(sent[0]["t"], "GUILD_COUNTS_UPDATE");
    assert_eq!(
        sent[0]["d"]["counts"],
        json!([{"guild_id": guild_id, "member_count": 2, "online_count": 1}])
    );
}

#[test]
fn a_joined_server_without_a_connection_is_a_placeholder_until_it_is_selected() {
    let (_dir, mut engine) = engine();
    engine.set_saved(vec![
        Saved {
            server_id: "srv".into(),
            name: "Alpha".into(),
        },
        Saved {
            server_id: "other".into(),
            name: "Beta".into(),
        },
    ]);
    engine.set_server(bootstrap("srv", "Alpha"));
    let ready = engine.build_ready("s", NOW).unwrap();
    let guilds = ready["guilds"].as_array().unwrap();
    assert_eq!(guilds.len(), 2, "the connected server is not listed twice");
    assert_eq!(guilds[1]["properties"]["name"], "Beta");
    assert_eq!(guilds[1]["channels"], json!([]));
    assert_eq!(guilds[1]["members"][0]["user"]["id"], ready["user"]["id"]);
    let placeholder = guilds[1]["id"].as_str().unwrap().to_owned();

    identified(&mut engine, 1);
    engine.take_effects();
    let frame = json!({"op": 14, "d": {"subscriptions": {placeholder.clone(): {"active": true, "sync": true}}}});
    let asked = engine.text(1, &frame.to_string(), NOW, &everyone_online);
    assert_eq!(
        asked,
        vec![Asked::Load {
            server_id: "other".into()
        }]
    );

    // Once it is connected it is a full guild under the same id, and a sync
    // is answered as usual.
    engine.set_server(bootstrap("other", "Beta"));
    assert_eq!(engine.guild("other", NOW).unwrap()["id"], placeholder);
    let ready = engine.build_ready("s", NOW).unwrap();
    assert_eq!(ready["guilds"].as_array().unwrap().len(), 2);
    let asked = engine.text(1, &frame.to_string(), NOW, &everyone_online);
    assert!(matches!(&asked[0], Asked::GuildSync { server_id, .. } if server_id == "other"));
}

#[test]
fn paged_sidebar_uses_one_presence_snapshot_and_keeps_dispatch_order() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    let initial = frames(&engine.take_effects());
    let guild = &initial[1]["d"]["guilds"][0];
    let id = guild["id"].as_str().unwrap();
    let channel = guild["channels"][0]["id"].as_str().unwrap();
    let request = json!({"op":14,"d":{"subscriptions":{id:{
        "member_list_channels":{channel:[[0,0],[1,2],[3,99],[u64::MAX,u64::MAX]]}
    }}}});
    let calls = std::cell::Cell::new(0);
    let asked = engine.text(1, &request.to_string(), NOW, &|_, user| {
        calls.set(calls.get() + 1);
        user == "u2"
    });
    assert!(asked.is_empty());
    assert_eq!(calls.get(), 2);
    let pages = frames(&engine.take_effects());
    assert_eq!(pages.len(), 4);
    for (i, page) in pages.iter().enumerate() {
        assert_eq!(page["s"], i + 2);
        assert_eq!(page["t"], "GUILD_MEMBER_LIST_UPDATE");
        assert_eq!(
            page["d"]["groups"],
            json!([{"id":"online","count":1},{"id":"offline","count":1}])
        );
    }
    let items = |i: usize| pages[i]["d"]["ops"][0]["items"].as_array().unwrap();
    assert_eq!(items(0)[0]["group"]["id"], "online");
    assert_eq!(items(1)[0]["member"]["user"]["username"], "alice");
    assert_eq!(items(1)[1]["group"]["id"], "offline");
    assert_eq!(items(2)[0]["member"]["user"]["username"], "benjamin");
    assert!(items(3).is_empty());
    engine.text(1, r#"{"op":1}"#, NOW, &everyone_online);
    assert_eq!(frames(&engine.take_effects()), [json!({"op":11})]);
}

#[test]
fn refresh_keeps_the_list_visible_and_replaces_only_changed_pages() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    identified(&mut engine, 2);
    engine.take_effects();
    let guild = engine.guild("srv", NOW).unwrap();
    let id = guild["id"].as_str().unwrap().to_string();
    let channel = guild["channels"][0]["id"].as_str().unwrap().to_string();
    let request = json!({"op":14,"d":{"subscriptions":{id.clone():{"member_list_channels":{channel.clone():[[0,0],[1,99]]}}}}});
    engine.text(1, &request.to_string(), NOW, &everyone_online);
    assert_eq!(frames(&engine.take_effects()).len(), 2);
    // A guild-only subscription must not cancel the sidebar.
    engine.text(
        1,
        &json!({"op":14,"d":{"subscriptions":{id.clone():{"sync":true}}}}).to_string(),
        NOW,
        &everyone_online,
    );
    for tick in 1..=10 {
        engine.publish_snapshot(guild.clone(), false, NOW + tick, &everyone_online);
        let sent = frames(&engine.take_effects());
        // Only the first one is news.
        assert_eq!(sent.len(), if tick == 1 { 2 } else { 0 });
        assert!(sent.iter().all(|f| f["t"] == "GUILD_SYNC"));
    }
    // Once in a while it goes out all the same.
    let later = NOW + 1 + SNAPSHOT_AGAIN_MS;
    engine.publish_snapshot(guild.clone(), false, later, &everyone_online);
    assert_eq!(frames(&engine.take_effects()).len(), 2);
    engine.publish_snapshot(guild.clone(), false, later + 1, &everyone_online);
    assert_eq!(frames(&engine.take_effects()).len(), 0);
    // After an event the page may know something else.
    engine.dispatch(&Dispatch {
        event: "GUILD_ROLE_UPDATE",
        data: json!({}),
    });
    assert_eq!(frames(&engine.take_effects()).len(), 2);
    engine.publish_snapshot(guild.clone(), false, later + 2, &everyone_online);
    assert_eq!(frames(&engine.take_effects()).len(), 2);
    let mut next = bootstrap("srv", "Alpha");
    next.members[1].username = "updated".into();
    engine.set_server(next);
    let guild = engine.guild("srv", NOW + 11).unwrap();
    engine.publish_snapshot(guild.clone(), false, NOW + 11, &everyone_online);
    let effects = engine.take_effects();
    let sent = frames(&effects);
    assert_eq!(sent.len(), 3);
    assert!(matches!(
        effects.last(),
        Some(Effect::Frame { conn: 1, .. })
    ));
    assert_eq!(sent[2]["t"], "GUILD_MEMBER_LIST_UPDATE");
    assert_eq!(sent[2]["d"]["ops"][0]["range"], json!([1, 99]));
    assert!(sent[2].to_string().contains("updated"));
    engine.publish_snapshot(guild.clone(), false, NOW + 12, &|_, u| u == "u1");
    let sent = frames(&engine.take_effects());
    // The members' presence is news, the community is not.
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["d"]["online_count"], 1);
    engine.text(
        1,
        &json!({"op":14,"d":{"subscriptions":{id:{"member_list_channels":{channel:null}}}}})
            .to_string(),
        NOW,
        &everyone_online,
    );
    engine.publish_snapshot(guild, false, NOW + 13, &everyone_online);
    assert_eq!(frames(&engine.take_effects()).len(), 0);
}

#[test]
fn initial_connection_or_removed_channel_cannot_reuse_old_member_windows() {
    let (_dir, mut engine) = engine();
    engine.set_server(bootstrap("srv", "Alpha"));
    identified(&mut engine, 1);
    engine.take_effects();
    let guild = engine.guild("srv", NOW).unwrap();
    let id = guild["id"].as_str().unwrap();
    let channel = guild["channels"][0]["id"].as_str().unwrap();
    let request =
        json!({"op":14,"d":{"subscriptions":{id:{"member_list_channels":{channel:[[0,99]]}}}}});
    for mode in ["new", "removed", "logout"] {
        engine.set_server(bootstrap("srv", "Alpha"));
        engine.text(1, &request.to_string(), NOW, &everyone_online);
        assert!(engine.connections[&1].members.is_some());
        engine.take_effects();
        if mode == "logout" {
            engine.remove_server("srv");
        } else {
            if mode == "removed" {
                let mut next = bootstrap("srv", "Alpha");
                next.channels.clear();
                engine.set_server(next);
            }
            let snapshot = engine.guild("srv", NOW).unwrap();
            engine.publish_snapshot(snapshot, mode == "new", NOW, &|_, _| false);
            let sent = frames(&engine.take_effects());
            assert_eq!(sent.len(), 1);
            assert_eq!(
                sent[0]["t"],
                if mode == "new" {
                    "GUILD_CREATE"
                } else {
                    "GUILD_SYNC"
                }
            );
        }
        assert!(engine.connections[&1].members.is_none());
    }
}

#[test]
fn a_removed_server_does_not_come_back_as_a_placeholder() {
    let (_dir, mut engine) = engine();
    engine.set_saved(vec![Saved {
        server_id: "before".into(),
        name: "Alpha".into(),
    }]);
    engine.set_server(bootstrap("before", "Alpha"));
    engine.set_server(bootstrap("now", "Beta"));
    engine.remove_server("before");
    let ready = engine.build_ready("s", NOW).unwrap();
    let guilds = ready["guilds"].as_array().unwrap();
    assert_eq!(guilds.len(), 1);
    assert_eq!(guilds[0]["properties"]["name"], "Beta");
}

#[test]
fn a_page_can_start_while_every_server_is_away() {
    let (_dir, mut engine) = engine();
    engine.set_saved(vec![Saved {
        server_id: "srv".into(),
        name: "Alpha".into(),
    }]);
    assert!(
        engine.build_ready("s", NOW).is_none(),
        "nobody is known yet"
    );
    let user = bootstrap("srv", "Alpha").user;
    engine.set_own(Some(("srv".into(), user)), None);
    let ready = engine.build_ready("s", NOW).unwrap();
    assert_eq!(ready["user"]["username"], "benjamin");
    assert_eq!(ready["guilds"][0]["properties"]["name"], "Alpha");
    assert_eq!(ready["guilds"][0]["channels"], json!([]));
    // The same person once the server is there.
    engine.set_server(bootstrap("srv", "Alpha"));
    let back = engine.build_ready("s", NOW).unwrap();
    assert_eq!(back["user"]["id"], ready["user"]["id"]);
    assert_eq!(back["guilds"][0]["id"], ready["guilds"][0]["id"]);
}

#[test]
fn a_failed_switch_ends_its_own_requests_but_not_a_message_that_waits() {
    let (_dir, mut engine) = engine();
    let before = engine.defer(NOW);
    let waiting = engine.defer(NOW + 5_000);
    engine.extend(waiting, NOW + 360_000);
    let asked = engine.defer(NOW + 6_000);
    let away = Response::error(503, "RELAY_AWAY", "Away.");
    engine.fail_since(NOW + 5_000, NOW + 9_000, &away);
    let answered: Vec<_> = engine
        .take_effects()
        .into_iter()
        .map(|effect| match effect {
            Effect::Answer { ticket, response } => (ticket, response.status),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(answered, [(asked, 503)]);
    assert_eq!(engine.expire(NOW + 30_000), Some(NOW + 360_000));
    engine.take_effects();
    engine.complete(before, Response::no_content());
    assert!(engine.take_effects().is_empty(), "it had run out");
}
