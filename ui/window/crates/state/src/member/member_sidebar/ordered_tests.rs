// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use serde_json::{json, Value};

fn group(id: &str, count: u32) -> Value {
    json!({"group": {"id": id, "count": count}})
}
fn person(id: u32) -> Value {
    json!({"member": {"user": {"id": id.to_string()}, "roles": []}})
}
fn frame(value: Value) -> MemberListUpdate {
    serde_json::from_value(value).unwrap()
}
fn first() -> Value {
    json!({
        "version": 1, "ranges": [[0, 99]], "digest": 4000739981u32,
        "groups": [{"id": "online", "count": 2}, {"id": "offline", "count": 1}],
        "ops": [{"op": "SYNC", "range": [0, 99], "items": [group("online", 2), person(1), person(2), group("offline", 1), person(3)]}],
    })
}
/// The third person comes online.
fn second() -> Value {
    json!({
        "version": 2, "base": 1, "ranges": [[0, 99]], "steps": [2, 2], "groups": [{"id": "online", "count": 3}, {"id": "offline", "count": 0}],
        "ops": [{"op": "DELETE", "index": 4}, {"op": "DELETE", "index": 3},
            {"op": "INSERT", "index": 3, "item": person(3)}, {"op": "UPDATE", "index": 0, "item": group("online", 3)}],
    })
}
fn names(entries: &[OrderedEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| match &entry.item {
            None => format!("{} ?", entry.index),
            Some(MemberListRow::Group(group)) => format!("{} {}:{}", entry.index, group.id, group.count),
            Some(MemberListRow::Member { item, .. }) => format!("{} {}", entry.index, item.user_id),
        })
        .collect()
}
fn entries(rows: &[(u32, Value)]) -> Vec<OrderedEntry> {
    let read = |item: &Value| MemberListRow::read(&serde_json::from_value(item.clone()).unwrap());
    rows.iter().map(|(index, item)| OrderedEntry { index: *index, item: read(item) }).collect()
}
fn groups(list: &[(&'static str, u32)]) -> Vec<MemberListGroup> {
    list.iter().map(|(id, count)| MemberListGroup { id: Str::Static(id), count: *count }).collect()
}

#[test]
fn a_frame_and_the_one_after_it() {
    let start = apply_ordered_frame(None, &frame(first()), Some(Id(3))).unwrap();
    assert!(!start.diff && start.last_step_for_user == Some(0));
    assert_eq!(names(&start.window.entries), ["0 online:2", "1 1", "2 2", "3 offline:1", "4 3"]);
    let next = apply_ordered_frame(Some(&start.window), &frame(second()), Some(Id(3))).unwrap();
    assert_eq!((next.diff, next.steps.len(), next.last_step_for_user), (true, 2, Some(1)));
    assert_eq!(names(&next.window.entries), ["0 online:3", "1 1", "2 2", "3 3"]);

    let ops = build_ordered_sync_ops(&next.window.ranges, &next.window.entries, &next.window.groups);
    assert_eq!((ops[0].0, ops[0].1.len()), ((0, 99), 4));
}

#[test]
fn frames_that_do_not_fit() {
    let start = apply_ordered_frame(None, &frame(first()), None).unwrap().window;
    let fails = |previous: Option<&OrderedWindow>, from: fn() -> Value, key: &str, value: Value| {
        let mut changed = from();
        changed[key] = value;
        apply_ordered_frame(previous, &frame(changed), None).unwrap_err()
    };
    use OrderedFrameFailure::*;
    assert_eq!(fails(Some(&start), second, "base", json!(0)), Base);
    assert_eq!(fails(None, second, "version", json!(2)), Base);
    assert_eq!(fails(Some(&start), second, "digest", json!(1)), Digest);
    assert_eq!(fails(Some(&start), second, "groups", json!([{"id": "online", "count": 4}])), Rows);
    assert_eq!(fails(Some(&start), second, "steps", json!([2, 1])), Malformed);
    assert_eq!(fails(Some(&start), second, "steps", json!([0, 4])), Malformed);
    assert_eq!(fails(Some(&start), second, "ops", json!([{"op": "INSERT", "index": 3}])), Malformed);
    assert_eq!(fails(None, first, "ranges", json!([[0, 100]])), Malformed);
    assert_eq!(fails(None, first, "ranges", json!([[0, 50], [50, 60]])), Malformed);
    assert_eq!(fails(None, first, "ops", json!([{"op": "MOVE", "index": 3}])), Malformed);
    let twice = json!([{"op": "SYNC", "range": [0, 99], "items": [group("online", 2), person(1), person(1), group("offline", 1), person(3)]}]);
    assert_eq!(fails(None, first, "ops", twice), Rows);
}

#[test]
fn operations_move_the_rows_after_them() {
    let mut rows = entries(&[(0, person(10)), (1, person(11)), (2, person(12)), (3, person(13))]);
    let item = |id| entries(&[(0, person(id))]).remove(0).item;
    let step = vec![OrderedOp::Insert(1, item(20)), OrderedOp::Delete(3), OrderedOp::Update(2, None)];
    apply_ordered_step(&mut rows, &step, &[(0, 99)]);
    assert_eq!(names(&rows), ["0 10", "1 20", "2 ?", "3 13"]);
    apply_ordered_step(&mut rows, &vec![OrderedOp::Invalidate((0, 1)), OrderedOp::Delete(0)], &[(0, 99)]);
    assert_eq!(names(&rows), ["1 ?", "2 13"]);
    apply_ordered_step(&mut rows, &vec![OrderedOp::Sync((1, 3), vec![item(1), item(2), item(3)])], &[(0, 2)]);
    assert_eq!(names(&rows), ["1 1", "2 2"]);
}

#[test]
fn groups_between_steps() {
    // Three online now; how many are offline is out of sight, so the count from before stays.
    let rows = entries(&[(0, group("online", 3)), (1, person(9)), (2, person(1))]);
    let before = groups(&[("online", 2), ("offline", 5)]);
    let after = groups(&[("online", 3), ("offline", 4)]);
    assert_eq!(derive_step_groups(&before, &after, &rows, &[(0, 2)]), Some(groups(&[("online", 3), ("offline", 5)])));

    // The heading of c moved one down: b between a and c has one more, although it ends with two more.
    let rows = entries(&[(0, group("a", 3)), (1, person(1)), (10, person(2)), (11, group("c", 4)), (12, person(3))]);
    let before = groups(&[("a", 3), ("b", 5), ("c", 4)]);
    let after = groups(&[("a", 3), ("b", 7), ("c", 4)]);
    let between = Some(groups(&[("a", 3), ("b", 6), ("c", 4)]));
    assert_eq!(derive_step_groups(&before, &after, &rows, &[(0, 1), (10, 12)]), between);

    // The offline heading is gone before the online one counts the third person: nothing fits.
    let rows = entries(&[(0, group("online", 2)), (1, person(1)), (2, person(2))]);
    let before = groups(&[("online", 2), ("offline", 1)]);
    assert_eq!(derive_step_groups(&before, &groups(&[("online", 3)]), &rows, &[(0, 99)]), None);
}
