//! Answers to the client's op 14 subscriptions: guild sync and the member
//! sidebar. See `docs/fluxer-bridge/gateway-protocol.md` section 5.

use crate::world::{self, Scope};
use crate::{Dispatch, Ids};
use relay_protocol::Bootstrap;
use serde_json::Value;

/// The widest member list window the client asks for.
const MAX_ROWS: u64 = 100;

/// `data` is the `d` of an op 14 frame. `server` finds the server behind a
/// guild snowflake. `online` says whether a Relay user id is online.
pub fn answer<'a>(
    data: &Value,
    ids: &mut dyn Ids,
    now_ms: u64,
    server: &dyn Fn(&str) -> Option<(&'a str, &'a Bootstrap)>,
    online: &dyn Fn(&str, &str) -> bool,
) -> Vec<Dispatch> {
    let mut out = Vec::new();
    let Some(subscriptions) = data.get("subscriptions").and_then(Value::as_object) else {
        return out;
    };
    for (guild_snowflake, wanted) in subscriptions {
        let Some(server_id) = ids.relay_id(crate::ids::Kind::Community, guild_snowflake) else {
            continue;
        };
        let Some((server_id, bootstrap)) = server(&server_id) else {
            continue;
        };
        let scope = Scope {
            server_id,
            own_user_id: &bootstrap.user.id,
            now_ms,
        };
        if wanted.get("sync").and_then(Value::as_bool) == Some(true) {
            out.push(Dispatch {
                event: "GUILD_SYNC",
                data: world::guild(&scope, ids, bootstrap),
            });
        }
        let Some(channels) = wanted
            .get("member_list_channels")
            .and_then(Value::as_object)
        else {
            continue;
        };
        let mut sidebar = None;
        for (channel_snowflake, ranges) in channels {
            let Some(key) = ids.relay_id(crate::ids::Kind::Channel, channel_snowflake) else {
                continue;
            };
            // A snowflake can still exist after a channel was removed, or
            // belong to another connected server with the same local ID.
            let Some(local) = key
                .strip_prefix(server_id)
                .and_then(|s| s.strip_prefix('/'))
            else {
                continue;
            };
            if !bootstrap.channels.iter().any(|channel| channel.id == local) {
                continue;
            }
            for range in ranges.as_array().into_iter().flatten() {
                let Some((start, end)) = window(range) else {
                    continue;
                };
                let rows = sidebar.get_or_insert_with(|| {
                    world::Sidebar::new(bootstrap, |user| online(server_id, user))
                });
                out.push(Dispatch {
                    event: "GUILD_MEMBER_LIST_UPDATE",
                    data: rows.window(&scope, ids, channel_snowflake, (start, end)),
                });
            }
        }
    }
    out
}

/// `[start, end]` with `start <= end` and at most 100 rows.
fn window(range: &Value) -> Option<(u64, u64)> {
    let pair = range.as_array()?;
    let (start, end) = (pair.first()?.as_u64()?, pair.get(1)?.as_u64()?);
    (pair.len() == 2 && start <= end && end - start < MAX_ROWS).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::IdMap;
    use serde_json::json;

    fn bootstrap() -> Bootstrap {
        serde_json::from_value(json!({
            "server_name": "Test",
            "server_id": "srv",
            "user": {"id": "u1", "username": "benjamin", "role": "admin"},
            "members": [
                {"id": "u1", "username": "benjamin", "role": "admin"},
                {"id": "u2", "username": "alice", "role": "member"}
            ],
            "channels": [{"id": "c1", "name": "general", "kind": "text", "topic": ""}],
            "voice_members": []
        }))
        .unwrap()
    }

    fn setup() -> (tempfile::TempDir, IdMap, Bootstrap, String, String) {
        let dir = tempfile::tempdir().unwrap();
        let mut ids = IdMap::open(dir.path()).unwrap();
        let data = bootstrap();
        let scope = Scope {
            server_id: "srv",
            own_user_id: "u1",
            now_ms: 1_765_454_400_000,
        };
        let guild = scope.guild_id(&mut ids);
        let channel = scope.channel_id(&mut ids, "c1");
        (dir, ids, data, guild, channel)
    }

    #[test]
    fn a_sync_request_gets_the_whole_guild_and_a_member_window_gets_its_rows() {
        let (_dir, mut ids, data, guild, channel) = setup();
        let request = json!({"subscriptions": {guild.clone(): {
            "active": true, "sync": true,
            "member_list_channels": {channel.clone(): [[0, 99]]}, "member_list_ops": 1
        }}});
        let out = answer(
            &request,
            &mut ids,
            1,
            &|id| (id == "srv").then_some(("srv", &data)),
            &|_, user| user == "u1",
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].event, "GUILD_SYNC");
        assert_eq!(out[0].data["id"], guild.as_str());
        assert_eq!(out[1].event, "GUILD_MEMBER_LIST_UPDATE");
        assert_eq!(out[1].data["channel_id"], channel.as_str());
        assert_eq!(out[1].data["online_count"], 1);
    }

    #[test]
    fn unknown_guilds_channels_and_bad_windows_are_skipped_without_panic() {
        let (_dir, mut ids, data, guild, channel) = setup();
        let find = |id: &str| (id == "srv").then_some(("srv", &data));
        for request in [
            json!(null),
            json!({"subscriptions": []}),
            json!({"subscriptions": {"999": {"sync": true}}}),
            json!({"subscriptions": {"not a number": {"sync": true}}}),
            json!({"subscriptions": {guild.clone(): {"member_list_channels": {"12345": [[0, 99]]}}}}),
            json!({"subscriptions": {guild.clone(): {"member_list_channels": {channel.clone(): [[5, 1], [0, 500], [0], "x", [-1, 4]]}}}}),
            json!({"subscriptions": {guild.clone(): {"member_list_channels": {channel.clone(): null}}}}),
        ] {
            assert!(
                answer(&request, &mut ids, 1, &find, &|_, _| true).is_empty(),
                "{request}"
            );
        }
    }

    #[test]
    fn deleted_and_foreign_channels_do_not_trigger_presence_lookups() {
        let (_dir, mut ids, data, guild, _) = setup();
        for key in ["srv/deleted", "another/c1", "srv2/c1"] {
            let channel = ids.snowflake(crate::ids::Kind::Channel, key, 1).to_string();
            let request = json!({"subscriptions": {guild.clone(): {
                "member_list_channels": {channel: [[0, 99]]}
            }}});
            assert!(answer(
                &request,
                &mut ids,
                1,
                &|_| Some(("srv", &data)),
                &|_, _| panic!("unexpected presence lookup")
            )
            .is_empty());
        }
    }

    #[test]
    fn a_partial_window_does_not_allocate_ids_for_hidden_rows() {
        let (_dir, mut ids, data, guild, channel) = setup();
        let request = json!({"subscriptions": {guild: {
            "member_list_channels": {channel: [[0,1]]}
        }}});
        let out = answer(&request, &mut ids, 1, &|_| Some(("srv", &data)), &|_, _| {
            true
        });
        assert_eq!(out[0].data["member_count"], 2);
        assert_eq!(
            out[0].data["ops"][0]["items"][1]["member"]["user"]["username"],
            "benjamin"
        );
        assert!(ids.existing(crate::ids::Kind::User, "srv/u2").is_none());
    }

    #[test]
    #[ignore = "manual timing, no machine-dependent threshold"]
    fn time_sidebar() {
        let (_dir, mut ids, mut data, guild, channel) = setup();
        data.members = (0..5000)
            .map(|i| {
                let mut user = data.user.clone();
                user.id = format!("person-{i}");
                user
            })
            .collect();
        let request = json!({"subscriptions": {guild: {
            "member_list_channels": {channel: [[0,99],[100,199],[4900,4999]]}
        }}});
        let mut session = crate::gateway::Session::open().0;
        session.on_frame(r#"{"op":2,"d":{"token":"t"}}"#);
        session.ready(json!({}));
        for _ in 0..6 {
            let now = std::time::Instant::now();
            let events = answer(&request, &mut ids, 1, &|_| Some(("srv", &data)), &|_, _| {
                true
            });
            assert_eq!(events.len(), 3);
            for event in events {
                assert_eq!(event.data["ops"][0]["items"].as_array().unwrap().len(), 100);
                std::hint::black_box(session.dispatch(&event));
            }
            eprintln!("sidebar {:?}", now.elapsed());
        }
    }
}
