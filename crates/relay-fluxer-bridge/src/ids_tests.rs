use super::*;

const CREATED_MS: u64 = 1_765_432_100_123;

#[test]
fn same_id_gives_same_snowflake_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut map = IdMap::open(dir.path()).unwrap();
    let channel = map.snowflake(Kind::Channel, "channel-a", CREATED_MS);
    let message = map.snowflake(Kind::Message, "message-a", CREATED_MS + 5);
    assert_eq!(
        map.snowflake(Kind::Channel, "channel-a", CREATED_MS + 999),
        channel
    );
    map.save().unwrap();
    drop(map);

    let mut reopened = IdMap::open(dir.path()).unwrap();
    assert_eq!(reopened.snowflake(Kind::Channel, "channel-a", 0), channel);
    assert_eq!(reopened.snowflake(Kind::Message, "message-a", 0), message);
    assert_eq!(
        reopened.relay_id(channel),
        Some((Kind::Channel, "channel-a"))
    );
    // A new id in an already used millisecond does not reuse a stored value.
    let next = reopened.snowflake(Kind::Message, "message-b", CREATED_MS);
    assert!(next > channel);
    assert_ne!(next, message);
}

#[test]
fn ids_in_one_millisecond_differ_and_keep_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut map = IdMap::open(dir.path()).unwrap();
    let first = map.snowflake(Kind::Message, "m1", CREATED_MS);
    let second = map.snowflake(Kind::Message, "m2", CREATED_MS);
    let third = map.snowflake(Kind::Message, "m3", CREATED_MS);
    assert!(first < second, "{first} < {second}");
    assert!(second < third, "{second} < {third}");
    for snowflake in [first, second, third] {
        assert_eq!(snowflake >> TIMESTAMP_SHIFT, CREATED_MS - EPOCH_MS);
    }
}

#[test]
fn snowflake_time_matches_created_ms() {
    let dir = tempfile::tempdir().unwrap();
    let mut map = IdMap::open(dir.path()).unwrap();
    let snowflake = map.snowflake(Kind::Community, "community", CREATED_MS);
    assert_eq!((snowflake >> 22) + EPOCH_MS, CREATED_MS);
    assert_eq!(EPOCH_MS, 1_420_070_400_000);
    // Before the epoch: clamped to the epoch, and never 0.
    let early = map.snowflake(Kind::User, "early", 1_000);
    assert_ne!(early, 0);
    assert_eq!(early >> 22, 0);
}

#[test]
fn unknown_snowflake_gives_none() {
    let dir = tempfile::tempdir().unwrap();
    let mut map = IdMap::open(dir.path()).unwrap();
    assert_eq!(map.relay_id(12345), None);
    let known = map.snowflake(Kind::Role, "role", CREATED_MS);
    assert_eq!(map.relay_id(known + 1), None);
    assert_eq!(map.relay_id(0), None);
}

#[test]
fn corrupt_file_starts_empty_and_keeps_the_old_file_aside() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("fluxer-ids.json"), b"{not json").unwrap();
    let mut map = IdMap::open(dir.path()).unwrap();
    assert_eq!(map.relay_id(1), None);
    assert!(!dir.path().join("fluxer-ids.json").exists());
    let aside: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("fluxer-ids.json.corrupt-"))
        .collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert_eq!(
        std::fs::read(dir.path().join(&aside[0])).unwrap(),
        b"{not json"
    );

    // The empty map works and saves a readable file again.
    let snowflake = map.snowflake(Kind::Channel, "c", CREATED_MS);
    map.save().unwrap();
    let reopened = IdMap::open(dir.path()).unwrap();
    assert_eq!(reopened.relay_id(snowflake), Some((Kind::Channel, "c")));
}

#[test]
fn same_relay_id_under_two_kinds_gets_two_snowflakes() {
    let dir = tempfile::tempdir().unwrap();
    let mut map = IdMap::open(dir.path()).unwrap();
    let as_channel = map.snowflake(Kind::Channel, "shared", CREATED_MS);
    let as_role = map.snowflake(Kind::Role, "shared", CREATED_MS);
    assert_ne!(as_channel, as_role);
    assert_eq!(map.relay_id(as_channel), Some((Kind::Channel, "shared")));
    assert_eq!(map.relay_id(as_role), Some((Kind::Role, "shared")));
}

#[test]
fn the_persons_own_id_survives_a_hard_stop_right_after_the_first_sign_in() {
    let dir = tempfile::tempdir().unwrap();
    let own = |map: &mut IdMap, at| map.snowflake(Kind::User, crate::world::OWN_USER_KEY, at);
    let first = own(&mut IdMap::open(dir.path()).unwrap(), CREATED_MS);
    // Nothing called `save`: Relay was stopped before its next regular one.
    let again = own(&mut IdMap::open(dir.path()).unwrap(), CREATED_MS + 60_000);
    assert_eq!(first, again);
}
