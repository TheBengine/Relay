use super::*;

fn place() -> Place {
    Place {
        channel_id: "10".into(),
        guild_id: Some("1".into()),
        message_id: "100".into(),
    }
}

fn rows(list: &[(&str, &[&str])]) -> Vec<Reaction> {
    list.iter()
        .map(|(emoji, users)| Reaction {
            emoji: emoji.to_string(),
            user_ids: users.iter().map(|u| u.to_string()).collect(),
        })
        .collect()
}

fn user(id: &str) -> String {
    format!("flake-{id}")
}

#[test]
fn reaction_snapshots_become_add_and_remove_events() {
    let before = rows(&[("👍", &["a", "b"]), ("🎉", &["a"])]);
    let after = rows(&[("👍", &["a"]), ("❤️", &["c"])]);
    let events = reaction_changes(&place(), &before, &after, user, emoji);
    let summary: Vec<(&str, String, String)> = events
        .iter()
        .map(|e| {
            (
                e.event,
                e.data["emoji"]["name"].as_str().unwrap().to_owned(),
                e.data["user_id"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("MESSAGE_REACTION_REMOVE", "👍".into(), "flake-b".into()),
            ("MESSAGE_REACTION_REMOVE", "🎉".into(), "flake-a".into()),
            ("MESSAGE_REACTION_ADD", "❤️".into(), "flake-c".into()),
        ]
    );
    assert_eq!(events[0].data["guild_id"], "1");
    assert_eq!(events[0].data["message_id"], "100");
}

#[test]
fn poll_votes_become_vote_events_with_answer_ids_from_one() {
    let before = rows(&[("relay-poll-vote:0", &["a"])]);
    let after = rows(&[("relay-poll-vote:1", &["a"]), ("relay-poll-vote:x", &["z"])]);
    let events = reaction_changes(&place(), &before, &after, user, emoji);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].event, "MESSAGE_POLL_VOTE_REMOVE");
    assert_eq!(events[0].data["answer_id"], 1);
    assert_eq!(events[1].event, "MESSAGE_POLL_VOTE_ADD");
    assert_eq!(events[1].data["answer_id"], 2);
}

#[test]
fn unchanged_snapshots_give_no_events() {
    let same = rows(&[("👍", &["a", "a", ""])]);
    assert!(reaction_changes(&place(), &same, &same, user, emoji).is_empty());
}

#[test]
fn typing_starts_only_for_new_people() {
    let now = vec![
        ("1".to_owned(), json!({"nick": null})),
        ("2".to_owned(), Value::Null),
    ];
    let events = typing_started("10", Some("5"), &["1".to_owned()], &now, 1_800_000_000);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event, "TYPING_START");
    assert_eq!(
        events[0].data,
        json!({"channel_id": "10", "user_id": "2", "timestamp": 1_800_000_000u64, "guild_id": "5"})
    );
    let dm = typing_started("10", None, &[], &now[..1], 1);
    assert!(dm[0].data.get("member").is_none());
}

#[test]
fn small_events_have_fluxers_fields() {
    assert_eq!(
        deleted("10", Some("1"), "100").data,
        json!({"id": "100", "channel_id": "10", "guild_id": "1"})
    );
    assert_eq!(
        deleted("10", None, "100").data,
        json!({"id": "100", "channel_id": "10"})
    );
    let created = message_event("MESSAGE_CREATE", json!({"id": "100"}), Some("1"));
    assert_eq!(created.data, json!({"id": "100", "guild_id": "1"}));
    assert_eq!(
        pins_changed("10", None, None).data,
        json!({"channel_id": "10", "last_pin_timestamp": null})
    );
    assert_eq!(acked("10", "100", 2).data["mention_count"], 2);
}

fn emoji(name: &str) -> Value {
    json!({"id": null, "name": name})
}
