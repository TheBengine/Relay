use super::routes::{decode_data_url, presence_update};
use super::*;
use crate::ids::IdMap;
use crate::{Request, Response};
use relay_protocol::{
    Channel, ConversationInfo, GroupInvitation, GroupPresence, MediaAsset, ReadState,
    SentGroupInvitation, UserPresence,
};
use serde_json::{json, Value};

const NOW_MS: u64 = 1_765_454_400_000; // 2025-12-11T12:00:00Z
const ME: &str = "1000";

fn user(id: &str, name: &str) -> User {
    let mut user = User {
        id: id.into(),
        username: name.to_lowercase(),
        role: "member".into(),
        ..User::default()
    };
    user.profile.display_name = name.into();
    user
}

/// The Friends service: Alex is a friend, Bo sent a request, Cy was asked,
/// Dee is blocked (and once was a friend), Eve shares only a group.
fn friends() -> Bootstrap {
    let mut b = Bootstrap {
        server_id: "fs".into(),
        server_name: "Friends".into(),
        user: user("me-fs", "Benjamin"),
        capabilities: vec![FRIENDS_SERVICE.into()],
        ..Bootstrap::default()
    };
    b.members = ["alex", "bo", "cy", "dee", "eve"]
        .iter()
        .map(|id| user(id, &id.to_uppercase()))
        .collect();
    b.social.friends = vec!["alex".into(), "dee".into()];
    b.social.incoming = vec!["bo".into()];
    b.social.outgoing = vec!["cy".into()];
    b.social.blocked = vec!["dee".into()];
    b.presence = vec![
        UserPresence {
            user_id: "alex".into(),
            status: "away".into(),
            text: "Lunch".into(),
            expires_at: Some(NOW_MS / 1000 + 3600),
            activity: None,
        },
        UserPresence {
            user_id: "me-fs".into(),
            status: "dnd".into(),
            text: "Busy".into(),
            ..UserPresence::default()
        },
    ];
    b.group_presence = vec![GroupPresence {
        channel_id: "g1".into(),
        user_id: "eve".into(),
        status: "online".into(),
    }];
    b.conversations = vec![
        ConversationInfo {
            channel_id: "g1".into(),
            kind: "group".into(),
            owner_id: "me-fs".into(),
            parent_id: None,
            archived: false,
            member_ids: vec!["me-fs".into(), "alex".into(), "eve".into()],
        },
        // A pair's private-call room: not a group the person made.
        ConversationInfo {
            channel_id: "pair".into(),
            kind: "group".into(),
            owner_id: "me-fs".into(),
            parent_id: None,
            archived: false,
            member_ids: vec!["me-fs".into(), "alex".into()],
        },
        ConversationInfo {
            channel_id: "pair-voice".into(),
            kind: "group_voice".into(),
            owner_id: "me-fs".into(),
            parent_id: Some("pair".into()),
            archived: false,
            member_ids: vec![],
        },
    ];
    b.channels = vec![Channel {
        voice_parent_id: None,
        id: "g1".into(),
        name: "Weekend".into(),
        kind: "text".into(),
        topic: String::new(),
        visibility: "private".into(),
        category_id: None,
        position: 0,
        can_send: true,
        can_join: true,
        can_stream: true,
        slowmode_seconds: 0,
        slowmode_bypass: false,
        can_manage_pins: false,
    }];
    b.group_invitations = vec![GroupInvitation {
        channel_id: "g2".into(),
        name: "Board games".into(),
        inviter_id: "alex".into(),
    }];
    b.group_invitations_sent = vec![SentGroupInvitation {
        channel_id: "g1".into(),
        invitee_id: "cy".into(),
    }];
    b.read_states = vec![ReadState {
        peer_id: Some("alex".into()),
        unread_count: 2,
        ..ReadState::default()
    }];
    b
}

/// A community with `social-v1`: Fay is a friend there, and Alex is also a
/// member (a different person to Relay until accounts are linked).
fn community() -> Bootstrap {
    let mut b = Bootstrap {
        server_id: "c1".into(),
        server_name: "Gamers".into(),
        user: user("me-c1", "Benjamin"),
        capabilities: vec![SOCIAL.into()],
        ..Bootstrap::default()
    };
    b.members = vec![user("fay", "Fay"), user("alex", "Alex"), user("gus", "Gus")];
    b.social.friends = vec!["fay".into()];
    b.presence = vec![UserPresence {
        user_id: "fay".into(),
        status: "online".into(),
        ..UserPresence::default()
    }];
    b.read_states = vec![ReadState {
        peer_id: Some("gus".into()),
        ..ReadState::default()
    }];
    b
}

struct Fixture {
    _dir: tempfile::TempDir,
    ids: IdMap,
    servers: Vec<Bootstrap>,
    local: Local,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ids = IdMap::open(dir.path()).unwrap();
        Fixture {
            _dir: dir,
            ids,
            servers: vec![community(), friends()],
            local: Local::default(),
        }
    }

    fn view(&self) -> View<'_> {
        View {
            servers: self.servers.iter().collect(),
            own_user: ME.into(),
            now_ms: NOW_MS,
            local: &self.local,
        }
    }

    fn user(&mut self, server: &str, id: &str) -> String {
        let key = user_key(server, id);
        crate::Ids::snowflake(&mut self.ids, crate::ids::Kind::User, &key, NOW_MS)
    }

    fn dm(&mut self, server: &str, peer: &str) -> String {
        crate::Ids::snowflake(
            &mut self.ids,
            crate::ids::Kind::DmChannel,
            &user_key(server, peer),
            NOW_MS,
        )
    }

    fn group(&mut self, channel: &str) -> String {
        crate::Ids::snowflake(&mut self.ids, crate::ids::Kind::GroupDm, channel, NOW_MS)
    }

    fn route(&mut self, method: &str, path: &str, body: Value) -> Option<Plan> {
        let request = Request {
            method: method.into(),
            path: path.into(),
            query: Vec::new(),
            body,
            raw: Vec::new(),
        };
        let servers: Vec<&Bootstrap> = self.servers.iter().collect();
        let mut local = self.local.clone();
        let plan = {
            let view = View {
                servers,
                own_user: ME.into(),
                now_ms: NOW_MS,
                local: &self.local,
            };
            route(&request, &mut self.ids, &view, &mut local)
        };
        self.local = local;
        plan
    }
}

fn relay(plan: Option<Plan>) -> (Vec<RelayCall>, Then, Vec<crate::Dispatch>) {
    match plan {
        Some(Plan::Relay { calls, then, after }) => (calls, then, after),
        other => panic!("expected Relay calls, got {other:?}"),
    }
}

fn answered(plan: Option<Plan>) -> (Response, Vec<crate::Dispatch>, bool) {
    match plan {
        Some(Plan::Now {
            response,
            dispatches,
            local_changed,
        }) => (response, dispatches, local_changed),
        other => panic!("expected an answer, got {other:?}"),
    }
}

// ---- relationships -------------------------------------------------------

#[test]
fn relationships_list_friends_service_first_with_relays_precedence() {
    let mut f = Fixture::new();
    let view_list = {
        let Fixture {
            ids,
            servers,
            local,
            ..
        } = &mut f;
        let view = View {
            servers: servers.iter().collect(),
            own_user: ME.into(),
            now_ms: NOW_MS,
            local,
        };
        relationships::list(ids, &view)
    };
    let kinds: Vec<(String, u64)> = view_list
        .iter()
        .map(|r| {
            (
                r["user"]["username"].as_str().unwrap().to_owned(),
                r["type"].as_u64().unwrap(),
            )
        })
        .collect();
    // Dee is blocked even though a stale friend entry is listed.
    assert_eq!(
        kinds,
        [
            ("dee".to_owned(), 2),
            ("alex".to_owned(), 1),
            ("bo".to_owned(), 3),
            ("cy".to_owned(), 4),
            ("fay".to_owned(), 1),
        ]
    );
    let alex = f.user("fs", "alex");
    let row = view_list.iter().find(|r| r["id"] == alex).unwrap();
    assert_eq!(row["user"]["global_name"], "ALEX");
    assert_eq!(row["user"]["discriminator"], "0000");
    assert_eq!(row["since"], iso(NOW_MS));
    // Alex on the community is another Fluxer user until accounts are linked.
    assert_ne!(f.user("c1", "alex"), alex);
}

#[test]
fn a_community_without_social_v1_adds_no_relationships() {
    let mut f = Fixture::new();
    f.servers[0].capabilities.clear();
    let Fixture {
        ids,
        servers,
        local,
        ..
    } = &mut f;
    let view = View {
        servers: servers.iter().collect(),
        own_user: ME.into(),
        now_ms: NOW_MS,
        local,
    };
    assert!(relationships::list(ids, &view)
        .iter()
        .all(|r| r["user"]["username"] != "fay"));
}

#[test]
fn relationship_diff_adds_updates_and_removes() {
    let old = vec![
        json!({"id": "1", "type": 3, "user": {"id": "1"}, "nickname": null}),
        json!({"id": "2", "type": 1, "user": {"id": "2"}, "nickname": null}),
    ];
    let new = vec![
        json!({"id": "1", "type": 1, "user": {"id": "1"}, "nickname": null}),
        json!({"id": "3", "type": 4, "user": {"id": "3"}, "nickname": null}),
    ];
    let events: Vec<_> = relationships::diff(&old, &new, &["3".to_owned()].into())
        .into_iter()
        .map(|d| (d.event, d.data["id"].as_str().unwrap().to_owned()))
        .collect();
    assert_eq!(
        events,
        [
            ("RELATIONSHIP_REMOVE", "2".to_owned()),
            ("RELATIONSHIP_UPDATE", "1".to_owned()),
            ("RELATIONSHIP_ADD", "3".to_owned()),
        ]
    );
    assert!(relationships::diff(&new, &new, &Default::default()).is_empty());
}

/// What the window hears when it goes from `before` to the servers of `f`:
/// the name and whether a notification is shown.
fn heard(f: &mut Fixture, before: &mut Vec<Value>) -> Vec<(String, bool)> {
    let Fixture {
        ids,
        servers,
        local,
        ..
    } = f;
    let mut after = local.clone();
    let view = View {
        servers: servers.iter().collect(),
        own_user: ME.into(),
        now_ms: NOW_MS,
        local,
    };
    let list = relationships::list(ids, &view);
    let news = relationships::news(ids, &view, &mut after.told);
    let events = relationships::diff(before, &list, &news);
    *before = list;
    *local = after;
    events
        .iter()
        .filter(|d| d.event != "RELATIONSHIP_REMOVE")
        .map(|d| {
            let name = d.data["user"]["username"].as_str().unwrap().to_owned();
            (name, d.event == "RELATIONSHIP_ADD")
        })
        .collect()
}

#[test]
fn a_new_friend_is_told_once_also_when_the_server_connects_late_after_a_restart() {
    let mut f = Fixture::new();
    f.servers.retain(is_friends_service);
    let mut page = Vec::new();
    // First run on this PC: friends the person already has are no news.
    assert!(heard(&mut f, &mut page).iter().all(|(_, told)| !told));
    // Cy accepts, Eve asks, and the person accepts Bo.
    let social = &mut f.servers[0].social;
    social.outgoing.clear();
    social.friends.extend(["cy".into(), "bo".into()]);
    social.incoming = vec!["eve".into()];
    let mut events = heard(&mut f, &mut page);
    events.sort();
    let row = |name: &str, told| (name.to_owned(), told);
    assert_eq!(
        events,
        [row("bo", false), row("cy", true), row("eve", true)]
    );
    assert!(heard(&mut f, &mut page).is_empty());

    // Restart: the window opens before the server answers.
    f.local = serde_json::from_str(&serde_json::to_string(&f.local).unwrap()).unwrap();
    let mut page = Vec::new();
    let server = f.servers.remove(0);
    assert!(heard(&mut f, &mut page).is_empty());
    f.servers.push(server);
    let events = heard(&mut f, &mut page);
    assert_eq!(events.len(), 5);
    assert!(events.iter().all(|(_, told)| !told), "{events:?}");

    // A member row that is missing for a moment does not make a new friend.
    let members = f.servers[0].members.clone();
    f.servers[0].members.retain(|u| u.id != "cy");
    heard(&mut f, &mut page);
    f.servers[0].members = members;
    assert_eq!(heard(&mut f, &mut page), [row("cy", false)]);

    // Asked while Relay was closed: READY holds it, and it is told once.
    f.servers[0].social.incoming.push("fay".into());
    f.servers[0].members.push(user("fay", "Fay"));
    let mut page = {
        let Fixture {
            ids,
            servers,
            local,
            ..
        } = &mut f;
        let view = View {
            servers: servers.iter().collect(),
            own_user: ME.into(),
            now_ms: NOW_MS,
            local,
        };
        relationships::list(ids, &view)
    };
    assert_eq!(heard(&mut f, &mut page), [row("fay", true)]);
    assert!(heard(&mut f, &mut page).is_empty());
}

#[test]
fn first_seen_time_is_kept_until_the_connected_server_says_it_ended() {
    let mut f = Fixture::new();
    f.servers.retain(is_friends_service);
    let alex = f.user("fs", "alex");
    let (one, two) = (json!({ "id": alex }), json!({"id": "2"}));
    let mut local = Local::default();
    let none = Local::default();
    let Fixture { ids, servers, .. } = &mut f;
    let view = |now_ms, servers: Vec<_>| View {
        servers,
        own_user: ME.into(),
        now_ms,
        local: &none,
    };
    let here = || servers.iter().collect::<Vec<_>>();
    let list = [one, two];
    assert!(relationships::remember_since(
        ids,
        &view(10, here()),
        &mut local,
        &list
    ));
    assert!(!relationships::remember_since(
        ids,
        &view(20, here()),
        &mut local,
        &list
    ));
    assert_eq!(local.since.get(&alex), Some(&10));
    // Not connected yet: Alex is still a friend.
    assert!(relationships::remember_since(
        ids,
        &view(30, vec![]),
        &mut local,
        &[]
    ));
    assert_eq!(local.since.get(&alex), Some(&10));
    assert!(relationships::remember_since(
        ids,
        &view(40, here()),
        &mut local,
        &[]
    ));
    assert!(local.since.is_empty());
}

#[test]
fn friend_request_by_name_goes_to_the_friends_service_with_relays_rule() {
    let mut f = Fixture::new();
    let (calls, then, _) = relay(f.route(
        "POST",
        "/users/@me/relationships",
        json!({"username": "@Alex_99", "discriminator": "0000"}),
    ));
    assert_eq!(then, Then::Social);
    assert_eq!(
        calls,
        [RelayCall {
            server_id: "fs".into(),
            method: Method::Post,
            path: "/api/people/requests".into(),
            body: json!({"handle": "alex_99"}),
        }]
    );
    let (response, ..) = answered(f.route(
        "POST",
        "/users/@me/relationships",
        json!({"username": "a!"}),
    ));
    assert_eq!(response.status, 400);

    f.servers.retain(|b| !is_friends_service(b));
    let (response, ..) = answered(f.route(
        "POST",
        "/users/@me/relationships",
        json!({"username": "alex"}),
    ));
    assert_eq!(response.status, 400);
}

#[test]
fn accept_block_unblock_and_remove_go_back_to_the_persons_server() {
    let mut f = Fixture::new();
    let bo = f.user("fs", "bo");
    let dee = f.user("fs", "dee");
    let fay = f.user("c1", "fay");
    let path = |p: &Option<Plan>| match p {
        Some(Plan::Relay { calls, .. }) => (
            calls[0].server_id.clone(),
            calls[0].method,
            calls[0].path.clone(),
        ),
        other => panic!("{other:?}"),
    };
    let accept = f.route(
        "PUT",
        &format!("/users/@me/relationships/{bo}"),
        Value::Null,
    );
    assert_eq!(
        path(&accept),
        ("fs".into(), Method::Post, "/api/friends/bo".into())
    );
    let block = f.route(
        "PUT",
        &format!("/users/@me/relationships/{fay}"),
        json!({"type": 2}),
    );
    assert_eq!(
        path(&block),
        ("c1".into(), Method::Post, "/api/blocks/fay".into())
    );
    let unblock = f.route(
        "DELETE",
        &format!("/users/@me/relationships/{dee}"),
        Value::Null,
    );
    assert_eq!(
        path(&unblock),
        ("fs".into(), Method::Delete, "/api/blocks/dee".into())
    );
    let remove = f.route(
        "DELETE",
        &format!("/users/@me/relationships/{fay}"),
        Value::Null,
    );
    assert_eq!(
        path(&remove),
        ("c1".into(), Method::Delete, "/api/friends/fay".into())
    );
    let (response, ..) = answered(f.route("DELETE", "/users/@me/relationships/123", Value::Null));
    assert_eq!(response.status, 404);
}

#[test]
fn a_friend_nickname_stays_on_this_pc_and_updates_the_row() {
    let mut f = Fixture::new();
    let alex = f.user("fs", "alex");
    let (response, events, changed) = answered(f.route(
        "PATCH",
        &format!("/users/@me/relationships/{alex}"),
        json!({"nickname": "Al"}),
    ));
    assert_eq!(response.status, 204);
    assert!(changed);
    assert_eq!(f.local.nicknames.get(&alex).map(String::as_str), Some("Al"));
    assert_eq!(events[0].event, "RELATIONSHIP_UPDATE");
    assert_eq!(events[0].data["nickname"], "Al");
}

// ---- DMs and groups -------------------------------------------------------

#[test]
fn opening_a_dm_gives_a_stable_channel_and_announces_it_once() {
    let mut f = Fixture::new();
    let fay = f.user("c1", "fay");
    let (response, events, _) =
        answered(f.route("POST", "/users/@me/channels", json!({"recipient_id": fay})));
    assert_eq!(response.status, 200);
    let channel = response.body.clone();
    assert_eq!(channel["type"], 1);
    assert_eq!(channel["recipients"][0]["id"], fay);
    assert_eq!(channel["id"], f.dm("c1", "fay"));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event, "CHANNEL_CREATE");
    let (again, events, _) =
        answered(f.route("POST", "/users/@me/channels", json!({"recipient_id": fay})));
    assert_eq!(again.body["id"], channel["id"]);
    assert!(events.is_empty(), "already listed: {events:?}");
}

#[test]
fn on_the_friends_service_only_an_unblocked_friend_can_be_messaged() {
    let mut f = Fixture::new();
    for peer in ["bo", "dee", "eve"] {
        let id = f.user("fs", peer);
        let (response, ..) =
            answered(f.route("POST", "/users/@me/channels", json!({"recipient_id": id})));
        assert_eq!(response.status, 403, "{peer}");
    }
    // Any member of a community can be messaged there.
    let gus = f.user("c1", "gus");
    let (response, ..) =
        answered(f.route("POST", "/users/@me/channels", json!({"recipient_id": gus})));
    assert_eq!(response.status, 200);
}

#[test]
fn a_private_call_opens_its_conversation() {
    let mut f = Fixture::new();
    let mut local = Local::default();
    assert!(!channels::open_called(&f.view(), &mut local));
    f.servers[0].social.calls = vec![relay_protocol::PrivateCall {
        id: "call".into(),
        channel_id: "room".into(),
        caller_id: "fay".into(),
        recipient_id: "me-c1".into(),
        state: "ringing".into(),
        expires_at: NOW_MS / 1000 + 30,
    }];
    local.closed_dms.insert(user_key("c1", "fay"));
    assert!(channels::open_called(&f.view(), &mut local));
    let keys = channels::direct_keys(&f.view().with_local(&local));
    assert!(keys.contains(&("c1".into(), "fay".into())));
    assert!(!channels::open_called(&f.view(), &mut local), "only once");
}

#[test]
fn the_dm_list_comes_from_read_states_and_closed_dms_stay_closed_until_unread() {
    let mut f = Fixture::new();
    let alex_dm = f.dm("fs", "alex");
    let gus_dm = f.dm("c1", "gus");
    let list = |f: &mut Fixture| -> Vec<String> {
        let Fixture {
            ids,
            servers,
            local,
            ..
        } = f;
        let view = View {
            servers: servers.iter().collect(),
            own_user: ME.into(),
            now_ms: NOW_MS,
            local,
        };
        channels::list(ids, &view)
            .iter()
            .filter(|c| c["type"] == 1)
            .map(|c| c["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let before = list(&mut f);
    assert!(before.contains(&alex_dm) && before.contains(&gus_dm));
    for dm in [&alex_dm, &gus_dm] {
        let (response, events, _) =
            answered(f.route("DELETE", &format!("/channels/{dm}"), Value::Null));
        assert_eq!(response.status, 204);
        assert_eq!(events[0].event, "CHANNEL_DELETE");
    }
    let after = list(&mut f);
    // Alex has unread messages, so that DM is shown again; Gus's stays closed.
    assert!(after.contains(&alex_dm));
    assert!(!after.contains(&gus_dm));
}

#[test]
fn groups_list_accepted_members_and_leave_out_private_call_rooms() {
    let mut f = Fixture::new();
    let g1 = f.group("g1");
    let pair = f.group("pair");
    let Fixture {
        ids,
        servers,
        local,
        ..
    } = &mut f;
    let view = View {
        servers: servers.iter().collect(),
        own_user: ME.into(),
        now_ms: NOW_MS,
        local,
    };
    let list = channels::list(ids, &view);
    let group = list.iter().find(|c| c["id"] == g1).expect("group listed");
    assert_eq!(group["type"], 3);
    assert_eq!(group["name"], "Weekend");
    assert_eq!(group["owner_id"], ME);
    let names: Vec<_> = group["recipients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["username"].as_str().unwrap())
        .collect();
    // Cy was invited but has not accepted.
    assert_eq!(names, ["alex", "eve"]);
    assert!(list.iter().all(|c| c["id"] != pair));
    let invitations = channels::invitations(ids, &view);
    assert_eq!(invitations[0]["name"], "Board games");
    assert_eq!(invitations[0]["inviter"]["username"], "alex");
}

#[test]
fn a_renamed_group_keeps_its_newest_message() {
    let old = [
        json!({"id": "7", "type": 3, "name": "Weekend", "last_message_id": null, "recipients": []}),
    ];
    let new = [
        json!({"id": "7", "type": 3, "name": "Holiday", "last_message_id": null, "recipients": []}),
    ];
    let events = channels::diff(&old, &new);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event, "CHANNEL_UPDATE");
    assert_eq!(events[0].data["name"], "Holiday");
    // The client reads null as "no messages".
    assert!(events[0].data.get("last_message_id").is_none());
}

#[test]
fn a_new_group_invites_friends_and_starts_with_only_its_owner() {
    let mut f = Fixture::new();
    let alex = f.user("fs", "alex");
    let (calls, then, _) = relay(f.route(
        "POST",
        "/users/@me/channels",
        json!({"recipients": [alex, alex]}),
    ));
    assert_eq!(calls[0].path, "/api/conversations");
    assert_eq!(
        calls[0].body,
        json!({"name": "ALEX", "kind": "group", "member_ids": ["alex"]})
    );
    let Then::GroupCreated { name } = then else {
        panic!()
    };
    let Fixture {
        ids,
        servers,
        local,
        ..
    } = &mut f;
    let view = View {
        servers: servers.iter().collect(),
        own_user: ME.into(),
        now_ms: NOW_MS,
        local,
    };
    let channel = routes::created_group(ids, &view, &json!({"channel_id": "g9"}), &name).unwrap();
    assert_eq!(channel["recipients"], json!([]));
    assert_eq!(channel["owner_id"], ME);

    // Not a friend, or more than seven friends: refused before any call.
    let bo = f.user("fs", "bo");
    let (response, ..) =
        answered(f.route("POST", "/users/@me/channels", json!({"recipients": [bo]})));
    assert_eq!(response.status, 400);
    let fay = f.user("c1", "fay");
    let (response, ..) =
        answered(f.route("POST", "/users/@me/channels", json!({"recipients": [fay]})));
    assert_eq!(response.status, 400);
}

#[test]
fn group_rename_leave_and_member_changes_use_relays_conversation_routes() {
    let mut f = Fixture::new();
    let g1 = f.group("g1");
    let (calls, then, _) = relay(f.route(
        "PATCH",
        &format!("/channels/{g1}"),
        json!({"name": " Trip "}),
    ));
    assert_eq!(
        (calls[0].method, calls[0].path.as_str()),
        (Method::Patch, "/api/conversations/g1")
    );
    assert_eq!(calls[0].body, json!({"name": "Trip"}));
    assert_eq!(
        then,
        Then::GroupRenamed {
            channel_id: "g1".into(),
            name: "Trip".into()
        }
    );

    let cy = f.user("fs", "cy");
    let eve = f.user("fs", "eve");
    let alex = f.user("fs", "alex");
    let (calls, ..) = relay(f.route(
        "DELETE",
        &format!("/channels/{g1}/recipients/{cy}"),
        Value::Null,
    ));
    assert_eq!(
        (calls[0].method, calls[0].path.as_str()),
        (Method::Delete, "/api/conversations/g1/invitations/cy")
    );
    let (calls, ..) = relay(f.route(
        "DELETE",
        &format!("/channels/{g1}/recipients/{eve}"),
        Value::Null,
    ));
    assert_eq!(calls[0].body, json!({"member_ids": ["me-fs", "alex"]}));
    let (calls, ..) = relay(f.route(
        "PUT",
        &format!("/channels/{g1}/recipients/{alex}"),
        Value::Null,
    ));
    assert_eq!(calls[0].path, "/api/conversations/g1/invitations");
    assert_eq!(calls[0].body, json!({"user_id": "alex"}));
    let (calls, _, after) = relay(f.route(
        "DELETE",
        &format!("/channels/{g1}/recipients/{ME}"),
        Value::Null,
    ));
    assert_eq!(
        (calls[0].method, calls[0].path.as_str()),
        (Method::Delete, "/api/conversations/g1")
    );
    assert_eq!(after[0].event, "CHANNEL_DELETE");
}

#[test]
fn channels_that_are_not_dms_or_groups_are_left_to_other_areas() {
    let mut f = Fixture::new();
    assert!(f
        .route("GET", "/channels/123/messages", Value::Null)
        .is_none());
    assert!(f.route("GET", "/guilds/1", Value::Null).is_none());
    let (response, ..) = answered(f.route("GET", "/users/@me/harvest", Value::Null));
    assert_eq!(response.status, 404);
    assert_eq!(response.body["code"], "UNKNOWN_ROUTE");
}

#[test]
fn private_channel_diff_reports_new_gone_renamed_and_member_changes() {
    let old = vec![
        json!({"id": "1", "type": 3, "name": "A", "owner_id": "9", "recipients": [{"id": "5"}]}),
        json!({"id": "2", "type": 1, "name": null, "owner_id": null, "recipients": []}),
    ];
    let new = vec![
        json!({"id": "1", "type": 3, "name": "B", "owner_id": "9", "recipients": [{"id": "6"}]}),
        json!({"id": "3", "type": 1, "name": null, "owner_id": null, "recipients": []}),
    ];
    let events: Vec<_> = channels::diff(&old, &new)
        .into_iter()
        .map(|d| d.event)
        .collect();
    assert_eq!(
        events,
        [
            "CHANNEL_DELETE",
            "CHANNEL_UPDATE",
            "CHANNEL_RECIPIENT_REMOVE",
            "CHANNEL_RECIPIENT_ADD",
            "CHANNEL_CREATE",
        ]
    );
}

#[test]
fn pinned_dms_and_notes_stay_on_this_pc() {
    let mut f = Fixture::new();
    let dm = f.dm("fs", "alex");
    let (_, events, changed) =
        answered(f.route("PUT", &format!("/users/@me/channels/{dm}/pin"), Value::Null));
    assert!(changed);
    assert_eq!(events[0].data, json!([dm]));
    let (response, ..) = answered(f.route("PUT", "/users/@me/channels/42/pin", Value::Null));
    assert_eq!(response.status, 404);
    let alex = f.user("fs", "alex");
    let (_, events, _) = answered(f.route(
        "PUT",
        &format!("/users/@me/notes/{alex}"),
        json!({"note": "met at LAN"}),
    ));
    assert_eq!(events[0].event, "USER_NOTE_UPDATE");
    assert_eq!(
        f.local.notes.get(&alex).map(String::as_str),
        Some("met at LAN")
    );
}

// ---- presence -------------------------------------------------------------

#[test]
fn presences_map_away_to_idle_and_show_no_text_from_a_shared_group() {
    let mut f = Fixture::new();
    let alex = f.user("fs", "alex");
    let eve = f.user("fs", "eve");
    let fay = f.user("c1", "fay");
    let Fixture {
        ids,
        servers,
        local,
        ..
    } = &mut f;
    let view = View {
        servers: servers.iter().collect(),
        own_user: ME.into(),
        now_ms: NOW_MS,
        local,
    };
    let list = presence::list(ids, &view);
    let find = |id: &str| list.iter().find(|p| p["user"]["id"] == id).unwrap().clone();
    assert_eq!(find(&alex)["status"], "idle");
    assert_eq!(find(&alex)["custom_status"]["text"], "Lunch");
    assert_eq!(find(&eve)["status"], "online");
    assert_eq!(find(&eve)["custom_status"], Value::Null);
    assert_eq!(find(&fay)["status"], "online");
    // The person's own presence is not in the list.
    assert!(list.iter().all(|p| p["user"]["id"] != ME));
}

#[test]
fn presence_diff_sends_changes_and_offline_for_people_who_left() {
    let old = vec![
        json!({"user": {"id": "1"}, "status": "online"}),
        json!({"user": {"id": "2"}, "status": "idle"}),
    ];
    let new = vec![json!({"user": {"id": "1"}, "status": "dnd"})];
    let events = presence::diff(&old, &new);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].data["status"], "offline");
    assert_eq!(events[0].data["user"]["id"], "2");
    assert_eq!(events[1].data["status"], "dnd");
}

#[test]
fn a_status_change_goes_to_every_server_that_keeps_presence_and_keeps_each_text() {
    let f = Fixture::new();
    let calls = presence_update(&json!({"status": "idle", "afk": false}), &f.view()).unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].server_id, "fs");
    assert_eq!(calls[0].path, "/api/presence");
    assert_eq!(calls[0].body["status"], "away");
    assert_eq!(calls[0].body["text"], "Busy");
    assert_eq!(calls[1].server_id, "c1");
    assert_eq!(calls[1].body["text"], "");

    let expires = iso(NOW_MS + 3_600_000);
    let calls = presence_update(
        &json!({"status": "online", "custom_status": {"text": "Gaming", "expires_at": expires}}),
        &f.view(),
    )
    .unwrap();
    assert!(calls.iter().all(|c| c.body["text"] == "Gaming"));
    assert_eq!(calls[0].body["expires_at"], NOW_MS / 1000 + 3600);

    let cleared = presence_update(&json!({"custom_status": null}), &f.view()).unwrap();
    assert!(cleared
        .iter()
        .all(|c| c.body["text"] == "" && c.body["expires_at"].is_null()));
}

#[test]
fn relays_custom_status_limits_are_kept() {
    let f = Fixture::new();
    let long = "x".repeat(129);
    assert!(presence_update(&json!({"custom_status": {"text": long}}), &f.view()).is_err());
    let late = iso(NOW_MS + 31 * 86_400_000);
    assert!(presence_update(
        &json!({"custom_status": {"text": "hi", "expires_at": late}}),
        &f.view()
    )
    .is_err());
    assert!(presence_update(&json!({"status": "sleeping"}), &f.view()).is_err());
    assert_eq!(presence::to_relay("offline"), Some("invisible"));
}

// ---- settings -------------------------------------------------------------

#[test]
fn the_pcs_language_is_the_locale_until_the_person_picks_one() {
    let mut f = Fixture::new();
    f.local.system_locale = Some("da".into());
    let (response, ..) = answered(f.route("GET", "/users/@me/settings", Value::Null));
    assert_eq!(response.body["locale"], "da");
    assert_eq!(response.body["time_format"], 0);
    let (response, ..) =
        answered(f.route("PATCH", "/users/@me/settings", json!({"locale": "en-US"})));
    assert_eq!(response.body["locale"], "en-US");
    // Never written to the file.
    assert!(!serde_json::to_string(&f.local)
        .unwrap()
        .contains("system_locale"));
}

#[test]
fn profile_badge_preview_is_empty() {
    let mut f = Fixture::new();
    let (response, ..) = answered(f.route("POST", "/users/@me/profile-badges/preview", json!({})));
    assert_eq!(
        response.body,
        json!({"profile_badges": [], "own_badges": []})
    );
}

#[test]
fn synced_preferences_are_kept_whole_and_the_base_hash_is_accepted() {
    let mut f = Fixture::new();
    let (response, _, changed) = answered(f.route(
        "PATCH",
        "/users/@me/settings",
        json!({"synced_preferences": "CgQIARAB", "synced_preferences_base_hash": "0".repeat(64)}),
    ));
    assert!(changed);
    assert_eq!(response.status, 200);
    assert_eq!(response.body["synced_preferences"], "CgQIARAB");
    // Clearing stores Fluxer's empty snapshot.
    let (response, ..) = answered(f.route(
        "PATCH",
        "/users/@me/settings",
        json!({"synced_preferences": null}),
    ));
    assert_eq!(response.body["synced_preferences"], "");
    // A bad key refuses the whole body: the theme is not stored either.
    let (response, ..) = answered(f.route(
        "PATCH",
        "/users/@me/settings",
        json!({"theme": "light", "no_such": 1}),
    ));
    assert_eq!(response.status, 400);
    let (response, ..) = answered(f.route("GET", "/users/@me/settings", Value::Null));
    assert_eq!(response.body["theme"], "dark");
}

#[test]
fn settings_are_fluxers_full_defaults_with_the_persons_changes_and_relay_status() {
    let mut f = Fixture::new();
    let (response, events, changed) = answered(f.route(
        "PATCH",
        "/users/@me/settings",
        json!({"theme": "light", "locale": "da"}),
    ));
    assert!(changed);
    assert_eq!(response.body["theme"], "light");
    assert_eq!(response.body["locale"], "da");
    assert_eq!(response.body["status"], "dnd");
    assert_eq!(response.body["custom_status"]["text"], "Busy");
    assert_eq!(response.body["afk_timeout"], 600);
    assert_eq!(events[0].event, "USER_SETTINGS_UPDATE");
    let (response, ..) = answered(f.route("PATCH", "/users/@me/settings", json!({"no_such": 1})));
    assert_eq!(response.status, 400);
    for key in [
        "status",
        "theme",
        "locale",
        "guild_folders",
        "custom_status",
        "friend_source_flags",
    ] {
        assert!(default_settings_has(key), "{key}");
    }
}

fn default_settings_has(key: &str) -> bool {
    local::default_user_settings().get(key).is_some()
}

#[test]
fn a_settings_patch_with_a_status_becomes_presence_calls() {
    let mut f = Fixture::new();
    let (calls, then, after) = relay(f.route(
        "PATCH",
        "/users/@me/settings",
        json!({"status": "invisible", "theme": "light"}),
    ));
    assert!(calls.iter().all(|c| c.body["status"] == "invisible"));
    let Then::Body(body) = then else { panic!() };
    assert_eq!(body["status"], "invisible");
    assert_eq!(body["theme"], "light");
    assert_eq!(after[0].event, "USER_SETTINGS_UPDATE");
    // A refused status leaves the other settings unchanged too.
    let (response, ..) = answered(f.route(
        "PATCH",
        "/users/@me/settings",
        json!({"status": "x", "theme": "coal"}),
    ));
    assert_eq!(response.status, 400);
    assert_eq!(f.local.settings.get("theme"), Some(&json!("light")));
}

#[test]
fn guild_notification_settings_merge_per_channel_and_become_relay_policies() {
    let mut f = Fixture::new();
    let guild = crate::Ids::snowflake(&mut f.ids, crate::ids::Kind::Community, "c1", NOW_MS);
    let channel =
        crate::Ids::snowflake(&mut f.ids, crate::ids::Kind::Channel, "c1/general", NOW_MS);
    let other = crate::Ids::snowflake(&mut f.ids, crate::ids::Kind::Channel, "c1/memes", NOW_MS);
    let path = format!("/users/@me/guilds/{guild}/settings");
    answered(f.route(
        "PATCH",
        &path,
        json!({"channel_overrides": {channel.clone(): {"message_notifications": 2}}}),
    ));
    let until = iso(NOW_MS + 3_600_000);
    let (response, events, _) = answered(f.route(
        "PATCH",
        &path,
        json!({
            "message_notifications": 1,
            "channel_overrides": {other.clone(): {"muted": true, "mute_config": {"end_time": until, "selected_time_window": 3600}}},
        }),
    ));
    assert_eq!(events[0].event, "USER_GUILD_SETTINGS_UPDATE");
    assert_eq!(
        response.body["channel_overrides"][&channel]["message_notifications"],
        2
    );
    assert_eq!(response.body["version"], 2);
    let policies = local::policies(&f.ids, &f.local, &guild, Some("fs"));
    let find = |scope: local::Scope| {
        policies
            .iter()
            .find(|(s, _)| *s == scope)
            .map(|(_, p)| p.clone())
            .unwrap()
    };
    assert_eq!(
        find(local::Scope::Community {
            server_id: "c1".into()
        })
        .mode,
        "mentions"
    );
    assert_eq!(
        find(local::Scope::Channel {
            server_id: "c1".into(),
            channel_id: "general".into()
        })
        .mode,
        "none"
    );
    let muted = find(local::Scope::Channel {
        server_id: "c1".into(),
        channel_id: "memes".into(),
    });
    assert_eq!(muted.muted_until, NOW_MS / 1000 + 3600);
    assert_eq!(muted.mode, "");
    // Muted with no end time is "until I turn it back on".
    assert_eq!(
        local::policy(&json!({"muted": true, "mute_config": null})).muted_until,
        u64::MAX
    );
}

#[test]
fn dm_and_group_notification_overrides_map_to_relay_scopes() {
    let mut f = Fixture::new();
    let dm = f.dm("c1", "gus");
    let group = f.group("g1");
    answered(f.route(
        "PATCH",
        "/users/@me/guilds/@me/settings",
        json!({"channel_overrides": {dm: {"muted": true}, group: {"message_notifications": 1}}}),
    ));
    let policies = local::policies(&f.ids, &f.local, "@me", Some("fs"));
    assert!(policies.contains(&(
        local::Scope::Direct {
            server_id: "c1".into(),
            peer_id: "gus".into()
        },
        local::Policy {
            hide_muted_channels: false,
            mode: String::new(),
            muted_until: u64::MAX
        },
    )));
    assert!(policies.iter().any(|(s, p)| *s
        == local::Scope::Channel {
            server_id: "fs".into(),
            channel_id: "g1".into()
        }
        && p.mode == "mentions"));
}

#[test]
fn the_local_file_round_trips_and_a_damaged_one_is_set_aside() {
    let dir = tempfile::tempdir().unwrap();
    let mut local = Local::default();
    local.notes.insert("1".into(), "hi".into());
    local.pinned_dms.push("2".into());
    local.save(dir.path()).unwrap();
    assert_eq!(Local::open(dir.path()).unwrap(), local);
    std::fs::write(dir.path().join("fluxer-people.json"), b"{not json").unwrap();
    assert_eq!(Local::open(dir.path()).unwrap(), Local::default());
    assert!(std::fs::read_dir(dir.path()).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .contains("corrupt")));
}

// ---- users and profiles ---------------------------------------------------

#[test]
fn own_user_has_the_fields_that_keep_fluxers_account_prompts_quiet() {
    let mut f = Fixture::new();
    f.servers[1].user.profile.avatar_url = Some("/api/profiles/me-fs/avatar".into());
    f.servers[1].user.profile.version = 26;
    f.servers[1].assets.push(MediaAsset {
        id: "a".into(),
        kind: "profile_banner".into(),
        name: "me-fs".into(),
        owner_id: "me-fs".into(),
        version: 3,
        url: String::new(),
    });
    let (response, ..) = answered(f.route("GET", "/users/@me", Value::Null));
    let me = response.body;
    assert_eq!(me["id"], ME);
    // The media route serves the picture under this hash.
    assert_eq!(me["avatar"], json!("1a"));
    assert_eq!(users::avatar_hash(&f.servers[1].user), json!("1a"));
    assert_eq!(me["banner"], json!("3"));
    assert_eq!(me["required_actions"], json!([]));
    assert_eq!(me["verified"], true);
    assert_eq!(me["account_tier"], "verified");
    assert_eq!(me["email"], Value::Null);
}

#[test]
fn profiles_answer_from_the_persons_server_with_no_mutual_friends() {
    let mut f = Fixture::new();
    f.servers[1].members[0].profile.bio = "Hi".into();
    f.servers[1].members[0].profile.appearance.pronouns = "they/them".into();
    let alex = f.user("fs", "alex");
    let (response, ..) = answered(f.route("GET", &format!("/users/{alex}/profile"), Value::Null));
    assert_eq!(response.body["user"]["id"], alex);
    assert_eq!(response.body["user_profile"]["bio"], "Hi");
    assert_eq!(response.body["user_profile"]["pronouns"], "they/them");
    assert_eq!(response.body["mutual_friends"], json!([]));
    // Alex is a contact of the Friends service, which is no community.
    assert_eq!(response.body["mutual_guilds"], json!([]));
    let member = f.user("c1", "alex");
    let community = crate::Ids::snowflake(&mut f.ids, crate::ids::Kind::Community, "c1", NOW_MS);
    let (response, ..) = answered(f.route("GET", &format!("/users/{member}/profile"), Value::Null));
    assert_eq!(
        response.body["mutual_guilds"],
        json!([{ "id": community, "nick": null }])
    );
    let (me, ..) = answered(f.route("GET", "/users/@me/profile", Value::Null));
    assert_eq!(me.body["user"]["id"], ME);
    assert_eq!(me.body["mutual_guilds"], json!([]));
    let (missing, ..) = answered(f.route("GET", "/users/77/profile", Value::Null));
    assert_eq!(missing.status, 404);
}

#[test]
fn the_reply_mention_preference_is_kept_and_checked() {
    let mut f = Fixture::new();
    let (saved, dispatches, changed) =
        answered(f.route("PATCH", "/users/@me", json!({"mention_flags": 1})));
    assert_eq!((saved.status, changed), (200, true));
    assert_eq!(saved.body["mention_flags"], 1);
    assert_eq!(dispatches[0].event, "USER_UPDATE");
    let (me, ..) = answered(f.route("GET", "/users/@me", Value::Null));
    assert_eq!(me.body["mention_flags"], 1);

    let dir = tempfile::tempdir().unwrap();
    f.local.save(dir.path()).unwrap();
    assert_eq!(
        local::Local::open(dir.path()).unwrap().reply_mention("@me"),
        1
    );

    for refused in [
        json!({"mention_flags": 3}),
        json!({"mention_flags": "1"}),
        json!({"mention_flags": 1, "bio": "x"}),
    ] {
        let (response, ..) = answered(f.route("PATCH", "/users/@me", refused));
        assert_eq!(response.status, 400);
    }
}

#[test]
fn a_profile_edit_becomes_one_save_for_every_server() {
    let mut f = Fixture::new();
    let png = "data:image/png;base64,iVBORw0KGgo=";
    let plan = f.route(
        "PATCH",
        "/users/@me",
        json!({"global_name": " Ben ", "pronouns": "he/him", "accent_color": null, "avatar": png, "banner": null}),
    );
    let Some(Plan::SaveProfile(edit)) = plan else {
        panic!("{plan:?}")
    };
    assert_eq!(edit.servers, ["fs", "c1"]);
    assert_eq!(edit.display_name.as_deref(), Some("Ben"));
    assert_eq!(edit.bio, None);
    assert_eq!(edit.accent, Some(0x5865f2));
    assert_eq!(
        edit.avatar,
        AvatarChange::Set(vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10])
    );
    assert_eq!(edit.banner, AvatarChange::Remove);
    for refused in [
        json!({"username": "x"}),
        json!({"pronouns": "a".repeat(33)}),
        json!({"avatar": "data:text/plain;base64,aGk="}),
    ] {
        let (response, ..) = answered(f.route("PATCH", "/users/@me", refused));
        assert_eq!(response.status, 400);
    }
}

#[test]
fn avatars_and_banners_resolve_to_the_right_server_and_user() {
    let mut f = Fixture::new();
    let alex = f.user("fs", "alex");
    let view = f.view();
    assert_eq!(
        users::media_request(&f.ids, &view, &format!("avatars/{alex}/1a.webp")),
        Some(users::Media::Avatar {
            server_id: "fs".into(),
            user_id: "alex".into()
        })
    );
    assert_eq!(
        users::media_request(&f.ids, &view, &format!("/banners/{ME}/3.png")),
        Some(users::Media::Banner {
            server_id: "fs".into(),
            user_id: "me-fs".into()
        })
    );
    assert_eq!(users::media_request(&f.ids, &view, "icons/1/2.png"), None);
    assert_eq!(
        users::media_request(&f.ids, &view, "avatars/999/2.png"),
        None
    );
}

// ---- mentions and READY ---------------------------------------------------

#[test]
fn read_state_mentions_and_saved_messages_are_left_to_messaging() {
    let mut f = Fixture::new();
    for (method, path) in [
        ("GET", "/users/@me/mentions"),
        ("DELETE", "/users/@me/mentions/55"),
        ("POST", "/users/@me/mentions/read"),
        ("GET", "/users/@me/saved-messages"),
        ("DELETE", "/users/@me/saved-messages/5"),
        ("GET", "/users/@me/memes"),
        ("POST", "/users/@me/favorite-gifs/resolve"),
        ("POST", "/users/@me/preload-messages"),
        ("POST", "/read-states/ack"),
    ] {
        assert!(
            f.route(method, path, Value::Null).is_none(),
            "{method} {path}"
        );
    }
}

// ---- sign-in ----------------------------------------------------------------

#[test]
fn sign_in_reads_name_at_server_and_never_answers_with_a_relay_token() {
    let mut f = Fixture::new();
    let plan = f.route(
        "POST",
        "/auth/login",
        json!({"login": "benjamin@relay.example.org", "password": "correct horse"}),
    );
    assert_eq!(
        plan,
        Some(Plan::SignIn {
            username: "benjamin".into(),
            host: Some("https://relay.example.org".into()),
            password: "correct horse".into(),
            invite: None,
        })
    );
    let Some(Plan::SignIn { host, .. }) = f.route(
        "POST",
        "/auth/login",
        json!({"email": "ben", "password": "x"}),
    ) else {
        panic!()
    };
    assert_eq!(host, None);
    let (response, ..) = answered(f.route("POST", "/auth/login", json!({"login": "ben"})));
    assert_eq!(response.status, 400);
    assert_eq!(auth::parse_login("a b"), None);
    assert_eq!(auth::parse_login("@host"), None);
    assert_eq!(
        auth::parse_login("me@http://10.0.0.2:8080/"),
        Some(("me".into(), Some("http://10.0.0.2:8080".into())))
    );

    let ok = auth::token_response("handle-1", json!({"id": ME, "username": "ben"}));
    assert_eq!(ok.body["user_id"], ME);
    assert_eq!(ok.body["token"], "handle-1");
}

#[test]
fn relays_second_factor_becomes_fluxers_mfa_step() {
    let mut f = Fixture::new();
    let mfa = auth::mfa_required("t1");
    assert_eq!(mfa.body["mfa"], true);
    assert_eq!(mfa.body["totp"], true);
    assert_eq!(
        f.route(
            "POST",
            "/auth/login/mfa/totp",
            json!({"ticket": "t1", "code": " 123456 "})
        ),
        Some(Plan::SecondFactor {
            ticket: "t1".into(),
            code: "123456".into()
        })
    );
    assert_eq!(
        auth::sign_in_error(auth::AUTHENTICATOR_INVALID).body["code"],
        "INVALID_MFA_CODE"
    );
    assert_eq!(
        auth::sign_in_error("Wrong password").body["message"],
        "Wrong password"
    );
}

#[test]
fn sign_up_sign_out_and_sessions() {
    let mut f = Fixture::new();
    let plan = f.route(
        "POST",
        "/auth/register",
        json!({"username": "ben@relay.example.org", "password": "pw", "global_name": "Ben", "invite_code": "abc"}),
    );
    assert_eq!(
        plan,
        Some(Plan::Register {
            username: "ben".into(),
            host: Some("https://relay.example.org".into()),
            password: "pw".into(),
            display_name: Some("Ben".into()),
            invite: Some("abc".into()),
        })
    );
    assert_eq!(
        f.route("POST", "/auth/logout", Value::Null),
        Some(Plan::SignOut)
    );

    let (calls, then, _) = relay(f.route("GET", "/auth/sessions", Value::Null));
    assert_eq!(then, Then::Sessions);
    assert_eq!(calls.len(), 2);
    assert!(calls
        .iter()
        .all(|c| c.path == "/api/sessions" && c.method == Method::Get));
    let list = auth::sessions(&[(
        "fs".into(),
        json!([{"id": "h1", "created_at": NOW_MS / 1000, "expires_at": 0, "current": true}]),
    )]);
    assert_eq!(list[0]["id_hash"], "fs:h1");
    assert_eq!(list[0]["current"], true);
    assert_eq!(list[0]["client_info"]["os"], "This PC");
    assert_eq!(list[0]["approx_last_used_at"], iso(NOW_MS));

    let (calls, ..) = relay(f.route(
        "POST",
        "/auth/sessions/logout",
        json!({"session_id_hashes": ["fs:h1", "c1:h2"]}),
    ));
    assert_eq!(calls[0].path, "/api/sessions/h1");
    assert_eq!(calls[1].server_id, "c1");
    for bad in [
        json!({"session_id_hashes": ["zz:h"]}),
        json!({"session_id_hashes": ["fs:a/b"]}),
        json!({}),
    ] {
        let (response, ..) = answered(f.route("POST", "/auth/sessions/logout", bad));
        assert_eq!(response.status, 400);
    }
    let (response, ..) = answered(f.route("POST", "/auth/sso/start", Value::Null));
    assert_eq!(response.status, 404);
}

#[test]
fn ready_gets_every_field_of_this_area() {
    let mut f = Fixture::new();
    f.local.notes.insert("5".into(), "note".into());
    let Fixture {
        ids,
        servers,
        local,
        ..
    } = &mut f;
    let view = View {
        servers: servers.iter().collect(),
        own_user: ME.into(),
        now_ms: NOW_MS,
        local,
    };
    let mut value = json!({"user": {"id": ME}, "guilds": []});
    ready(ids, &view, &mut value);
    for key in [
        "relationships",
        "private_channels",
        "presences",
        "user_settings",
        "user_guild_settings",
        "notes",
        "pinned_dms",
        "users",
    ] {
        assert!(value.get(key).is_some(), "{key}");
    }
    assert_eq!(value["user"]["id"], ME);
    assert_eq!(value["user"]["has_password"], true);
    assert!(value["user"].get("bio").is_some());
    assert_eq!(value["user_settings"]["status"], "dnd");
    assert_eq!(value["notes"]["5"], "note");
    assert_eq!(value["user_guild_settings"][0]["guild_id"], Value::Null);
    let users = value["users"].as_array().unwrap();
    assert!(users.iter().any(|u| u["username"] == "eve"));
    assert!(users.iter().all(|u| u["id"] != ME));
}

// ---- helpers --------------------------------------------------------------

#[test]
fn iso_times_round_trip_and_relays_sqlite_form_parses() {
    assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso(NOW_MS), "2025-12-11T12:00:00.000Z");
    assert_eq!(iso(951_782_400_000), "2000-02-29T00:00:00.000Z");
    for ms in [0, NOW_MS, NOW_MS + 123, 951_782_400_000] {
        assert_eq!(parse_iso(&iso(ms)), Some(ms));
    }
    assert_eq!(parse_iso("2025-12-11 12:00:00"), Some(NOW_MS));
    assert_eq!(parse_iso("2025-12-11T14:00:00+02:00"), Some(NOW_MS));
    assert_eq!(parse_iso("2025-12-11T12:00:00.5Z"), Some(NOW_MS + 500));
    assert_eq!(parse_iso("yesterday"), None);
}

#[test]
fn base64_pictures_decode_and_garbage_does_not() {
    assert_eq!(
        decode_data_url("data:image/gif;base64,R0lG").unwrap(),
        b"GIF"
    );
    assert_eq!(decode_data_url("aGk=").unwrap(), b"hi");
    assert_eq!(decode_data_url("a*b"), None);
    assert_eq!(decode_data_url("data:image/png,raw"), None);
    assert_eq!(decode_data_url(""), None);
}

#[test]
fn notifications_from_the_page_are_cleaned_and_stay_inside_the_page() {
    let (title, body, url) =
        super::notification("Bob\u{7}", "hi\nthere\u{1b}", Some("/channels/@me/12")).unwrap();
    assert_eq!(
        (title.as_str(), body.as_str(), url.as_str()),
        ("Bob", "hi\nthere", "/channels/@me/12")
    );
    assert_eq!(
        super::notification("x", &"y".repeat(400), None)
            .unwrap()
            .1
            .len(),
        256
    );
    assert!(super::notification(" ", "body", None).is_none());
    for bad in [
        "https://evil.example/",
        "//evil.example/x",
        "/channels/<script>",
        "javascript:alert(1)",
    ] {
        assert!(super::notification("t", "b", Some(bad)).is_none(), "{bad}");
    }
}

#[test]
fn fluxers_privacy_review_counts_as_done() {
    let settings = local::default_user_settings();
    assert_eq!(settings["privacy_setup_version"], 1);
    assert!(settings["privacy_setup_completed_at"].is_string());
}

#[test]
fn a_password_change_checks_the_current_one_and_then_signs_in_again() {
    let mut f = Fixture::new();
    let body = json!({ "current_password": "old password", "new_password": "a new password" });
    let (calls, then, _) = relay(f.route("POST", "/users/@me/password", body.clone()));
    assert!(calls
        .iter()
        .all(|c| c.path == "/api/password" && c.method == Method::Patch && c.body == body));
    assert_eq!(
        then,
        Then::PasswordChanged {
            password: "a new password".into()
        }
    );
    for refused in [
        json!({ "new_password": "a new password" }),
        json!({ "current_password": "old password", "new_password": "too short" }),
        json!({ "current_password": "old password", "new_password": "x".repeat(257) }),
    ] {
        let (response, ..) = answered(f.route("POST", "/users/@me/password", refused));
        assert_eq!(response.status, 400);
    }
}

#[test]
fn a_wrong_current_password_is_told_at_its_own_field() {
    let wrong = auth::password_error("Sign in again");
    assert_eq!(wrong.status, 400);
    assert_eq!(wrong.body["errors"][0]["path"], "current_password");
    assert_eq!(
        wrong.body["errors"][0]["message"],
        "This is not your current password."
    );
    let weak = auth::password_error("Password must not contain your name");
    assert_eq!(weak.body["errors"][0]["path"], "new_password");
    assert_eq!(
        weak.body["errors"][0]["message"],
        "Password must not contain your name"
    );
}

#[test]
fn the_relay_session_marker_cannot_be_typed() {
    assert!(super::auth::RELAY_SESSION.starts_with('\u{1}'));
    assert_eq!(super::auth::no_open_session().status, 401);
}
