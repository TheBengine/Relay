// SPDX-License-Identifier: AGPL-3.0-or-later

//! The connection against a server that the test plays itself. Chance is always one half here.

use super::transport::still::{opened, Line};
use super::transport::Heard;
use super::*;
use crate::session::session;
use crate::timers::pass;
use base::Id;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const ME: Id = Id(1_000_000_000_000_000_001);
const GUILD: Id = Id(1_100_000_000_000_000_001);

fn say(line: &Line, frame: Value) {
    (line.hear)(Heard::Text(frame.to_string()));
}

fn connect() -> Rc<Line> {
    session().pretend(ME, "secret");
    connection().configure(Some("ws://relay.test/gateway".into()));
    connection().install(Surroundings {
        selected_guild: || Some(GUILD),
        presence: || Some(Presence { status: "online".into(), ..Presence::default() }),
        is_mobile: || false,
        shows_restored_view: || false,
    });
    assert!(connection().start());
    let line = next_line();
    assert_eq!(line.url, "ws://relay.test/gateway?v=1&encoding=json&compress=none");
    line
}

fn next_line() -> Rc<Line> {
    let mut lines = opened();
    assert_eq!(lines.len(), 1, "one new connection");
    lines.remove(0)
}

fn ready(session: &str, user: Id) -> Value {
    let user = json!({"id": user, "username": "a", "discriminator": "0000", "global_name": null, "avatar": null,
        "avatar_color": null, "flags": 0});
    json!({"op": 0, "t": "READY", "s": 1, "d": {"session_id": session, "user": user, "guilds": []}})
}

fn hello(line: &Line) {
    say(line, json!({"op": 10, "d": {"heartbeat_interval": 40_000}}));
}

/// The kinds of what was sent since the last call.
fn sent(line: &Line) -> Vec<Value> {
    line.sent.take()
}

fn live() -> Rc<Line> {
    let line = connect();
    hello(&line);
    sent(&line);
    say(&line, ready("one", ME));
    assert!(connection().ready.get_untracked());
    line
}

#[test]
fn identifies_and_beats() {
    let line = connect();
    assert!(connection().connecting.get_untracked());
    hello(&line);
    let identify = &sent(&line)[0];
    assert_eq!(identify["op"], 2);
    assert_eq!(identify["d"]["token"], "secret");
    assert_eq!(identify["d"]["flags"], 30);
    assert_eq!(identify["d"]["initial_guild_id"], json!(GUILD));
    assert_eq!(identify["d"]["presence"]["status"], "online");
    say(&line, ready("one", ME));
    let now = connection();
    assert!(now.ready.get_untracked() && now.connected.get_untracked() && !now.connecting.get_untracked());
    assert!(now.has_synced_guild(GUILD));
    assert_eq!(sent(&line), Vec::<Value>::new());
    pass(33_501.0);
    assert_eq!(sent(&line), [json!({"op": 1, "d": 1})]);
    say(&line, json!({"op": 11}));
    pass(20_000.0);
    assert!(now.connected.get_untracked());
}

#[test]
fn resumes_after_a_loss() {
    let line = live();
    say(&line, json!({"op": 0, "t": "TYPING_NOBODY_KNOWS", "s": 7, "d": {}}));
    (line.hear)(Heard::Close { code: 1006, reason: String::new() });
    let now = connection();
    assert!(!now.connected.get_untracked() && now.ready.get_untracked());
    pass(4001.0);
    assert!(now.interrupted.get_untracked());
    let line = next_line();
    hello(&line);
    let resume = json!({"op": 6, "d": {"token": "secret", "session_id": "one", "seq": 7}});
    assert_eq!(sent(&line), [resume]);
    say(&line, json!({"op": 0, "t": "RESUMED", "s": 8, "d": {}}));
    assert!(now.connected.get_untracked() && !now.interrupted.get_untracked());
    assert_eq!(sent(&line)[0]["op"], 3);
}

#[test]
fn a_refused_resume_identifies_again() {
    let line = live();
    say(&line, json!({"op": 7}));
    assert_eq!(line.closed.get(), Some(4000));
    pass(1001.0);
    let line = next_line();
    hello(&line);
    sent(&line);
    say(&line, json!({"op": 9, "d": false}));
    pass(501.0);
    assert_eq!(sent(&line)[0]["op"], 2);
}

#[test]
fn silence_ends_a_connection() {
    let line = live();
    pass(33_501.0);
    assert_eq!(sent(&line).len(), 1);
    pass(15_001.0);
    assert_eq!(line.closed.get(), Some(4000));
}

#[test]
fn a_refused_token_ends_the_session() {
    let line = live();
    let refused = Rc::new(RefCell::new(0));
    let count = refused.clone();
    let _told = session().on_invalidated(move || *count.borrow_mut() += 1);
    (line.hear)(Heard::Close { code: 4004, reason: String::new() });
    assert_eq!(*refused.borrow(), 1);
    pass(100_000.0);
    assert!(opened().is_empty() && !connection().ready.get_untracked());
}

#[test]
fn another_users_ready_is_refused() {
    let line = connect();
    hello(&line);
    say(&line, ready("one", Id(5)));
    assert_eq!(line.closed.get(), Some(4000));
}

#[test]
fn asks_and_events_in_order() {
    let line = live();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let note = seen.clone();
    let _told = on_event(move |event| note.borrow_mut().push(event.name().to_string()));
    say(&line, json!({"op": 0, "t": "MESSAGE_DELETE", "s": 2, "d": {"id": "1", "channel_id": "2"}}));
    say(&line, json!({"op": 0, "t": "MESSAGE_DELETE", "s": 3, "d": "broken"}));
    say(&line, json!({"op": 0, "t": "STAGE_INSTANCE_UPDATE", "s": 4, "d": "broken"}));
    assert!(seen.borrow().is_empty());
    pass(51.0);
    assert_eq!(*seen.borrow(), ["MESSAGE_DELETE"]);
    assert!(connection().connected.get_untracked());

    let other = Id(9);
    connection().sync_guild(other, false);
    connection().sync_guild(other, false);
    let asked = sent(&line);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["op"], 14);
    assert_eq!(asked[0]["d"]["subscriptions"]["9"]["sync"], true);
    let subscription = GuildSubscription {
        member_list_channels: Some(BTreeMap::from([(Id(3), vec![(0, 99)])])),
        focused_channel_id: Some(None),
        ..GuildSubscription::default()
    };
    assert!(connection().update_subscriptions(&BTreeMap::from([(other, subscription)])));
    let expected = json!({"9": {"member_list_channels": {"3": [[0, 99]]}, "focused_channel_id": null}});
    assert_eq!(sent(&line)[0]["d"]["subscriptions"], expected);
    let request = MemberRequest { guild_ids: vec![other, other], limit: Some(0), ..MemberRequest::default() };
    assert!(connection().request_guild_members(request));
    assert_eq!(sent(&line), [json!({"op": 8, "d": {"guild_ids": ["9"], "limit": 0}})]);
}
