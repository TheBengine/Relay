use super::*;

fn poll(multiple: bool) -> RelayPoll {
    RelayPoll {
        question: "Pizza?".into(),
        options: vec!["Yes".into(), "No".into(), "Maybe".into()],
        multiple,
    }
}

fn votes(rows: &[(usize, &[&str])]) -> Vec<Reaction> {
    rows.iter()
        .map(|(index, users)| Reaction {
            emoji: vote_emoji(*index),
            user_ids: users.iter().map(|u| u.to_string()).collect(),
        })
        .collect()
}

#[test]
fn content_is_byte_for_byte_what_the_egui_client_writes() {
    assert_eq!(
        poll(false).content(),
        r#"relay-poll:v1:{"question":"Pizza?","options":["Yes","No","Maybe"],"multiple":false}"#
    );
    assert_eq!(RelayPoll::parse(&poll(true).content()), Some(poll(true)));
}

#[test]
fn parse_refuses_what_the_egui_client_refuses() {
    for bad in [
        "hello".to_owned(),
        format!("{PREFIX}{{\"question\":\"Q\",\"options\":[\"A\"],\"multiple\":false}}"),
        format!("{PREFIX}{{\"question\":\" \",\"options\":[\"A\",\"B\"],\"multiple\":false}}"),
        format!(
            "{PREFIX}{{\"question\":\"Q\",\"options\":[\"Yes\",\" yes \"],\"multiple\":false}}"
        ),
        format!(
            "{PREFIX}{{\"question\":\"Q\",\"options\":[\"A\",\"B\"],\"multiple\":false,\"x\":1}}"
        ),
        format!("{PREFIX}{}", "x".repeat(8200)),
    ] {
        assert_eq!(RelayPoll::parse(&bad), None, "{bad:.80}");
    }
}

#[test]
fn fluxer_poll_becomes_a_relay_poll() {
    let request = json!({
        "question": {"text": "Pizza?"},
        "answers": [
            {"poll_media": {"text": "Yes", "emoji": {"name": "🍕"}}},
            {"poll_media": {"text": "No"}},
            {"poll_media": {"text": "Maybe"}}
        ],
        "duration": 24,
        "allow_multiselect": true
    });
    assert_eq!(RelayPoll::from_fluxer(&request), Ok(poll(true)));
}

#[test]
fn fluxer_polls_outside_relays_limits_are_refused_with_the_field() {
    let one = json!({"question": {"text": "Q"}, "answers": [{"poll_media": {"text": "A"}}]});
    assert_eq!(
        RelayPoll::from_fluxer(&one).unwrap_err().path,
        "poll.answers"
    );
    let long = json!({"question": {"text": "q".repeat(301)}, "answers": [{"poll_media": {"text": "A"}}, {"poll_media": {"text": "B"}}]});
    assert_eq!(
        RelayPoll::from_fluxer(&long).unwrap_err().path,
        "poll.question.text"
    );
    let anonymous = json!({"question": {"text": "Q"}, "answers": [{"poll_media": {"text": "A"}}, {"poll_media": {"text": "B"}}], "anonymous_voting": true});
    assert_eq!(
        RelayPoll::from_fluxer(&anonymous).unwrap_err().path,
        "poll.anonymous_voting"
    );
}

#[test]
fn single_choice_counts_only_the_first_vote_like_egui() {
    let rows = votes(&[(0, &["alice"]), (1, &["alice", "bob"]), (99, &["mallory"])]);
    assert_eq!(
        poll(false).voters(&rows),
        vec![vec!["alice".to_owned()], vec!["bob".to_owned()], vec![]]
    );
    assert_eq!(
        poll(true).voters(&rows)[1],
        vec!["alice".to_owned(), "bob".to_owned()]
    );
}

#[test]
fn fluxer_poll_shows_counts_from_one_and_own_vote() {
    let rows = votes(&[(0, &["alice"]), (2, &["bob", "carol"])]);
    let value = poll(false).to_fluxer(&rows, "bob");
    assert_eq!(
        value["answers"][2],
        json!({"answer_id": 3, "poll_media": {"text": "Maybe"}})
    );
    assert_eq!(
        value["results"]["answer_counts"],
        json!([{"id": 1, "count": 1, "me_voted": false}, {"id": 3, "count": 2, "me_voted": true}])
    );
    assert_eq!(value["expiry"], NO_EXPIRY);
    assert_eq!(value["anonymous_voting"], false);
}

#[test]
fn voting_becomes_reaction_changes() {
    let rows = votes(&[(0, &["me"]), (1, &["you"])]);
    let single = poll(false);
    assert_eq!(
        single.vote_changes(&rows, "me", &[2]).unwrap(),
        vec![(vote_emoji(0), false), (vote_emoji(1), true)]
    );
    assert_eq!(single.vote_changes(&rows, "me", &[1]).unwrap(), vec![]);
    assert_eq!(
        single.vote_changes(&rows, "me", &[]).unwrap(),
        vec![(vote_emoji(0), false)]
    );
    assert!(single.vote_changes(&rows, "me", &[1, 2]).is_err());
    assert!(single.vote_changes(&rows, "me", &[4]).is_err());
    assert!(single.vote_changes(&rows, "me", &[0]).is_err());
    let multi = poll(true);
    assert_eq!(
        multi.vote_changes(&rows, "me", &[1, 3, 3]).unwrap(),
        vec![(vote_emoji(2), true)]
    );
}

#[test]
fn vote_reactions_are_recognised() {
    assert_eq!(vote_index("relay-poll-vote:7"), Some(7));
    assert_eq!(vote_index("relay-poll-vote:"), None);
    assert_eq!(vote_index("relay-poll-vote:-1"), None);
    assert_eq!(vote_index("👍"), None);
    assert!(is_vote("relay-poll-vote:x"));
    assert!(!is_vote("👍"));
}
