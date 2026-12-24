// SPDX-License-Identifier: AGPL-3.0-or-later

use super::updates::merge_member_list_sync_ops;
use super::*;
use crate::guild_members;
use host::gateway::event::MemberListUpdate;
use host::session::session;
use serde_json::{json, Value};

const GUILD: Id = Id(1);
const CHANNEL: Id = Id(2);

fn person(id: u32, status: &str) -> Value {
    json!({"member": {"user": {"id": id.to_string(), "username": "x"}, "roles": [], "presence": {"status": status}}})
}
fn group(id: &str, count: u32) -> Value {
    json!({"group": {"id": id, "count": count}})
}
fn tell(value: Value) {
    let mut update = json!({"guild_id": "1", "id": "everyone", "channel_id": "2", "member_count": 3, "online_count": 2});
    update.as_object_mut().unwrap().extend(value.as_object().unwrap().clone());
    member_sidebar().handle_guild_member_list_update(&serde_json::from_value::<MemberListUpdate>(update).unwrap());
}
fn rows() -> Vec<String> {
    let list = member_sidebar().get_list(GUILD, CHANNEL).unwrap();
    let name = |row: &MemberListRow| match row {
        MemberListRow::Group(group) => format!("{}:{}", group.id, group.count),
        MemberListRow::Member { item, .. } => item.user_id.to_string(),
    };
    list.rows.iter().map(|(index, row)| format!("{index} {}", name(row))).collect()
}
fn subscribe() {
    member_sidebar().subscribe_to_channel(GUILD, CHANNEL, &[(0, 99)], None);
}
fn sync(from: u32, to: u32, items: Vec<Value>) -> Value {
    json!({"op": "SYNC", "range": [from, to], "items": items})
}

#[test]
fn the_list_a_real_server_sent() {
    let start: Value = serde_json::from_str(include_str!("../../../../base/fixtures/start.json")).unwrap();
    let sent = start["events"].as_array().unwrap().iter().find(|event| event["t"] == "GUILD_MEMBER_LIST_UPDATE").unwrap();
    let update: MemberListUpdate = serde_json::from_value(sent["d"].clone()).unwrap();
    let store = member_sidebar();
    let (guild, channel) = (update.guild_id.cloned().unwrap(), update.channel_id.cloned().unwrap());
    store.handle_guild_member_list_update(&update);
    assert!(store.get_list(guild, channel).is_none(), "nobody looks at it");
    assert!(!store.subscribe_to_channel(guild, channel, &[(0, 99)], Some("list")), "not claimed");
    store.claim_member_list_subscription(guild, channel, Some("list"));
    store.subscribe_to_channel(guild, channel, &[(0, 99)], Some("list"));
    assert!(!store.has_hydrated_ranges(guild, channel, &[(0, 99)]));
    store.handle_guild_member_list_update(&update);

    let list = store.get_list(guild, channel).unwrap();
    assert_eq!((list.rows.len(), list.items.len(), list.online_count), (7, 5, 4));
    assert!(store.has_hydrated_ranges(guild, channel, &[(0, 99)]));
    assert_eq!(store.get_live_online_count(guild), Some(4));
    let last = &list.items[&6];
    assert_eq!(store.get_presence(guild, channel, last.user_id).as_deref(), Some("offline"));
    let member = store.materialize_item_member(guild, Some(last)).unwrap();
    assert_eq!(member.user.username, "Troll");
    assert!(guild_members().get_member(guild, last.user_id).is_some());

    store.release_member_list_subscription(guild, channel, "other");
    assert!(store.has_active_member_list_subscription());
    store.release_member_list_subscription(guild, channel, "list");
    let list = store.get_list(guild, channel).unwrap();
    assert!(!store.has_active_member_list_subscription() && list.requested_ranges.is_empty() && list.rows.len() == 7);
}

#[test]
fn updates_wait_for_each_other() {
    subscribe();
    let groups = json!([{"id": "online", "count": 2}, {"id": "offline", "count": 1}]);
    let all = vec![group("online", 2), person(1, "online"), person(2, "idle"), group("offline", 1), person(3, "offline")];
    tell(json!({"groups": groups, "ops": [sync(0, 99, all)]}));
    let before = member_sidebar().get_list(GUILD, CHANNEL).unwrap();
    assert_eq!(rows(), ["0 online:2", "1 1", "2 2", "3 offline:1", "4 3"]);

    tell(json!({"groups": groups, "ops": [sync(1, 2, vec![person(4, "dnd"), person(2, "idle")])]}));
    tell(json!({"groups": groups, "ops": [sync(2, 2, vec![person(1, "online")])]}));
    assert_eq!(rows()[1], "1 1", "at most once a second");
    member_sidebar().flush_pending_list_update(&(GUILD, "everyone".into()));
    assert_eq!(rows(), ["0 online:2", "1 4", "2 1", "3 offline:1", "4 3"]);
    let after = member_sidebar().get_list(GUILD, CHANNEL).unwrap();
    assert!(Rc::ptr_eq(&before.items[&4], &after.items[&4]), "the same person stays the same");

    session().pretend(Id(1), "token");
    tell(json!({"groups": groups, "ops": [sync(2, 2, vec![person(1, "dnd")])]}));
    assert_eq!(member_sidebar().get_presence(GUILD, CHANNEL, Id(1)).as_deref(), Some("dnd"), "the own status at once");
    member_sidebar().handle_local_presence_update(Id(1), &"idle".into(), None);
    assert_eq!(member_sidebar().get_presence(GUILD, CHANNEL, Id(1)).as_deref(), Some("idle"));

    // The last group is empty now and its rows are gone.
    tell(json!({"groups": [{"id": "online", "count": 2}, {"id": "offline", "count": 0}], "ops": [sync(3, 99, vec![group("offline", 0)])]}));
    member_sidebar().flush_pending_list_update(&(GUILD, "everyone".into()));
    assert_eq!(rows(), ["0 online:2", "1 4", "2 1"]);

    member_sidebar().subscribe_to_channel(GUILD, CHANNEL, &[(0, 1)], None);
    assert_eq!(rows(), ["0 online:2", "1 4"]);
    member_sidebar().subscribe_to_channel(GUILD, Id(9), &[(0, 99)], None);
    tell(json!({"groups": [], "ops": [sync(0, 99, vec![])]}));
    assert_eq!(member_sidebar().get_live_online_count(GUILD), Some(2), "an update for the channel before is dropped");
}

#[test]
fn overlapping_ranges_become_one() {
    let read = |items: &[u32]| -> Vec<Option<MemberListRow>> {
        items.iter().map(|id| MemberListRow::read(&serde_json::from_value(person(*id, "online")).unwrap())).collect()
    };
    let merged = merge_member_list_sync_ops([((0, 2), read(&[1, 2, 3])), ((10, 11), read(&[7, 8])), ((2, 4), read(&[4, 5]))]);
    let ids: Vec<_> = merged.iter().map(|(range, items)| (*range, items.iter().map(|row| row.as_ref()?.user_id()).collect::<Vec<_>>())).collect();
    let some = |id| Some(Id(id));
    assert_eq!(ids, [((0, 4), vec![some(1), some(2), some(4), some(5), None]), ((10, 11), vec![some(7), some(8)])]);
}

#[test]
fn ordered_frames() {
    subscribe();
    let full = |version: u32| {
        json!({"version": version, "ranges": [[0, 99]], "groups": [{"id": "online", "count": 2}],
            "ops": [sync(0, 99, vec![group("online", 2), person(1, "online"), person(2, "online")])]})
    };
    let joins = |base: u32| {
        json!({"version": base + 1, "base": base, "ranges": [[0, 99]], "groups": [{"id": "online", "count": 3}], "steps": [2],
            "ops": [{"op": "INSERT", "index": 1, "item": person(3, "online")}, {"op": "UPDATE", "index": 0, "item": group("online", 3)}]})
    };
    let store = member_sidebar();
    tell(joins(1));
    assert!(!store.get_list(GUILD, CHANNEL).unwrap().has_received_initial_payload, "there is nothing to build on");
    tell(full(1));
    assert_eq!(rows(), ["0 online:2", "1 1", "2 2"]);
    tell(joins(1));
    assert_eq!(rows(), ["0 online:3", "1 3", "2 1", "3 2"]);
    let motion = store.get_list(GUILD, CHANNEL).unwrap().motion;
    assert_eq!((motion.seq, motion.animate, motion.anchor), (2, false, true));

    tell(joins(5));
    tell(joins(2));
    assert_eq!(rows().len(), 4, "after a frame that does not fit, only a whole one counts");
    tell(full(7));
    assert_eq!(rows().len(), 3);

    store.handle_gateway_disconnected();
    tell(joins(7));
    assert_eq!(rows().len(), 3);
    tell(full(1));
    tell(joins(1));
    assert_eq!(rows().len(), 4);

    let kept = store.capture_recent_lists(2);
    assert!(kept.is_empty(), "never sent while not connected");
    store.handle_guild_delete(GUILD);
    assert!(store.get_list(GUILD, CHANNEL).is_none() && !store.has_active_member_list_subscription());
}
