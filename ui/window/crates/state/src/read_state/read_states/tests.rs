// SPDX-License-Identifier: AGPL-3.0-or-later

//! The hard cases of the counting, with values worked out from the TypeScript source.

use super::*;
use crate::channel::dimension::{dimension, ChannelDimensions};
use crate::navigation::navigation::{RouteParams, RouterLocation};
use crate::{
    forum_read_state, guild_read_state, notification_auto_ack, slots, thread_guilds, thread_memberships, user_guild_settings,
    users, Message,
};
use host::gateway::event;
use serde_json::{json, Value};

thread_local! {
    static FOCUSED: Cell<bool> = const { Cell::new(true) };
    static SENT: RefCell<Vec<(Id, Id)>> = const { RefCell::new(Vec::new()) };
    static FAILS: Cell<bool> = const { Cell::new(false) };
}

const TEXT: Id = Id(30);
const MUTED: Id = Id(31);
const FORUM: Id = Id(32);
const DM: Id = Id(40);
const THREAD: Id = Id(50);
const POST: Id = Id(60);

fn read<T: serde::de::DeserializeOwned>(json: Value) -> T {
    serde_json::from_value(json).unwrap()
}

fn user(id: u32) -> Value {
    json!({"id": id.to_string(), "username": "u"})
}

/// One community (10) with a channel, a muted one, a forum with a post and a thread that was joined, and a direct message.
fn begin() {
    let me: wire::User = read(user(1));
    host::session::session().pretend(Id(1), "token");
    users().handle_gateway_ready(&host::session::session().account_key().unwrap(), &me, false);
    let threads = json!([
        {"id": "50", "type": 11, "guild_id": "10", "parent_id": "30", "last_message_id": "200", "member": {"user_id": "1", "flags": 0},
         "thread_metadata": {"archived": false}},
        {"id": "60", "type": 11, "guild_id": "10", "parent_id": "32", "last_message_id": "200", "owner_id": "3",
         "thread_metadata": {"archived": false}},
    ]);
    let list = json!([
        {"id": "30", "type": 0, "guild_id": "10", "last_message_id": "200"},
        {"id": "31", "type": 0, "guild_id": "10", "last_message_id": "200"},
        {"id": "32", "type": 15, "guild_id": "10", "last_message_id": "60"},
        {"id": "40", "type": 1, "recipients": [user(3)], "last_message_id": "200"},
    ]);
    let guild: Vec<wire::GuildReady> = read(json!([{
        "id": "10",
        "properties": {"id": "10", "name": "Ten", "owner_id": "1", "features": ["RELAY_OPEN", "THREADS"]},
        "roles": [{"id": "10", "permissions": base::Permissions::VIEW_CHANNEL}, {"id": "11", "permissions": "0"}],
        "members": [{"user": user(1), "roles": ["11"], "joined_at": "2024-01-01T00:00:00Z"}],
        "threads": threads,
    }]));
    let list: Vec<wire::Channel> = read(list);
    guilds().handle_gateway_ready(&guild);
    thread_guilds().handle_gateway_ready(&guild);
    crate::guild_members().handle_gateway_ready(&guild, false);
    crate::channels().handle_gateway_ready(&list.iter().collect::<Vec<_>>());
    channel_threads().handle_gateway_ready(&guild);
    crate::permission().handle_gateway_ready();
    let muted: Vec<wire::UserGuildSettings> =
        read(json!([{"guild_id": "10", "channel_overrides": {"31": {"channel_id": "31", "muted": true}}}]));
    user_guild_settings().handle_gateway_ready(&muted);

    slots::WINDOW_IS_FOCUSED.fill(|_| FOCUSED.get());
    http_answers();
    crate::notification::notification_auto_ack::start();
    crate::guild::guild_read_state::start();
    let states: Vec<wire::ReadState> = read(json!([
        {"id": "30", "last_message_id": "200", "mention_count": 0, "version": "5"},
        {"id": "31", "last_message_id": "200"}, {"id": "32", "last_message_id": "60"}, {"id": "40", "last_message_id": "200"},
        {"id": "50", "last_message_id": "200"}, {"id": "60", "last_message_id": "200"},
    ]));
    let threads: Vec<wire::Channel> = read(threads);
    rx::batch(|| read_states().handle_gateway_ready(&states, &list.iter().chain(&threads).collect::<Vec<_>>()));
}

fn http_answers() {
    http::answer_with(|request| {
        let http::Body::Json(body) = &request.body else { return http::Reply::of(204, Value::Null) };

        if FAILS.get() {
            return http::Reply::of(500, json!({}));
        }
        let mut answers = Vec::new();
        for entry in body["read_states"].as_array().unwrap() {
            let id = |name: &str| Id::parse(entry[name].as_str().unwrap()).unwrap();
            SENT.with_borrow_mut(|sent| sent.push((id("channel_id"), id("message_id"))));
            answers.push(json!({"id": entry["channel_id"], "last_message_id": entry["message_id"], "version": "6",
                "mention_count": entry["mention_count"].as_u64().unwrap_or(0)}));
        }
        http::Reply::of(200, json!({"read_states": answers}))
    });
}

fn message(id: u64, channel: Id, author: u32, more: Value) -> wire::Message {
    let mut json = json!({"id": id.to_string(), "channel_id": channel, "type": 0, "content": "a", "author": user(author),
        "timestamp": "2026-01-01T00:00:00Z"});
    json.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    read(json)
}

fn comes(id: u64, channel: Id, author: u32, more: Value) {
    rx::batch(|| read_states().handle_incoming_message(channel, &message(id, channel, author, more)));
}

/// These messages of person 3 are loaded, to the newest.
fn loads(channel: Id, ids: &[u64]) {
    loads_as(channel, ids, |_| ());
}
fn loads_as(channel: Id, ids: &[u64], change: impl FnOnce(&mut LoadedMessages)) {
    let list: Vec<Rc<Message>> = ids.iter().map(|id| Rc::new(Message::new(&message(*id, channel, 3, json!({}))))).collect();
    let mut loaded = LoadedMessages { buffered: list.clone(), list, has_newest_messages: true, ..LoadedMessages::default() };
    change(&mut loaded);
    MESSAGES_IN_TEST.with_borrow_mut(|all| all.insert(channel, loaded));
    rx::batch(|| read_states().handle_load_messages(channel, false, &[]));
}

fn opens(channel: Id) {
    let guild_id = crate::channels().get_channel(channel).unwrap().guild_id.or(Some(Id::ME));
    let place = RouteParams { guild_id, channel_id: Some(channel), ..RouteParams::default() };
    rx::batch(|| crate::navigation().update_from_router(RouterLocation::default(), place));
}

fn acks(channel: Id, message: u64, mentions: u32, manual: bool, version: &str) {
    let mut event: event::MessageAck =
        read(json!({"channel_id": channel, "message_id": Id(message), "mention_count": mentions, "version": version}));
    event.manual = manual;
    rx::batch(|| read_states().handle_message_ack(&event));
}

fn counts(channel: Id) -> (bool, u32, u32) {
    let states = read_states();
    (states.has_unread(channel), states.get_unread_count(channel), states.get_mention_count(channel))
}

#[test]
fn a_message_in_a_channel_that_is_not_open() {
    begin();
    assert_eq!(counts(TEXT), (false, 0, 0));
    comes(201, TEXT, 3, json!({}));
    comes(202, TEXT, 3, json!({"mentions": [user(1)]}));
    comes(203, TEXT, 3, json!({"mention_roles": ["11"]}));
    comes(204, TEXT, 3, json!({"mention_everyone": true}));
    comes(205, TEXT, 3, json!({"mention_roles": ["99"], "mentions": [user(3)]}));
    assert_eq!(counts(TEXT), (true, 5, 3));
    assert_eq!(read_states().get_oldest_unread_message_id(TEXT), Some(Id(201)));
    // The same again, as after connecting anew: unread once.
    comes(205, TEXT, 3, json!({}));
    assert_eq!(counts(TEXT), (true, 5, 3));
    assert!(guild_read_state().guild_is_unread(Id(10)) && guild_read_state().any_guild_unread());
    assert_eq!(guild_read_state().mention_count_for_guild(Some(Id(10))), 3);

    // A private message counts as a mention.
    comes(201, DM, 3, json!({}));
    assert_eq!(counts(DM), (true, 1, 1));
    assert_eq!(guild_read_state().mention_count_for_guild(None), 1);
    assert_eq!((guild_read_state().mention_count_across_guilds(false), guild_read_state().mention_count_across_guilds(true)), (4, 3));
    assert_eq!(read_states().mention_channel_ids(), [TEXT, DM]);
    comes(206, TEXT, 3, json!({"mentions": [user(1)]}));
    assert_eq!(read_states().mention_channel_ids(), [DM, TEXT], "the newest at the end");
}

#[test]
fn a_message_in_the_open_channel_is_read_and_told_together() {
    begin();
    loads(TEXT, &[200]);
    opens(TEXT);
    assert!(notification_auto_ack().is_automatic_ack_enabled(TEXT));
    comes(201, TEXT, 3, json!({"mentions": []}));
    comes(202, TEXT, 3, json!({}));
    assert_eq!(counts(TEXT), (false, 0, 0));
    assert_eq!(read_states().ack_message_id(TEXT), Some(Id(202)));
    host::timers::pass(2900.0);
    assert!(SENT.with_borrow(Vec::is_empty), "waits for more");
    host::timers::pass(200.0);
    assert_eq!(SENT.take(), [(TEXT, Id(202))]);
    assert_eq!(read_states().get(TEXT).in_flight_ack_message_id.get(), None);

    // Scrolled up: not read, and read again only when somebody asks.
    let scrolled = |top| Some(ChannelDimensions { scroll_top: top, scroll_height: 1000.0, offset_height: 400.0 });
    dimension().record_channel_dimensions(TEXT, scrolled(100.0));
    comes(203, TEXT, 3, json!({}));
    assert_eq!(counts(TEXT), (true, 1, 0));
    dimension().record_channel_dimensions(TEXT, scrolled(599.0));
    read_states().handle_channel_ack_with_sticky_unread(TEXT);
    assert_eq!(counts(TEXT), (false, 0, 0));
    assert_eq!(read_states().get_visual_unread_message_id(TEXT), Some(Id(203)), "the line stays");
    comes(204, TEXT, 3, json!({}));
    assert_eq!(read_states().get_visual_unread_message_id(TEXT), Some(Id(203)));

    // The window lies behind another.
    FOCUSED.set(false);
    dimension().record_channel_dimensions(TEXT, scrolled(600.0));
    comes(205, TEXT, 3, json!({}));
    assert_eq!(counts(TEXT), (true, 1, 0));
}

#[test]
fn an_own_message_reads_the_channel() {
    begin();
    comes(201, TEXT, 3, json!({"mentions": [user(1)]}));
    comes(202, TEXT, 1, json!({}));
    assert_eq!(counts(TEXT), (false, 0, 0));
    assert_eq!(read_states().ack_message_id(TEXT), Some(Id(202)));
    host::timers::pass(5000.0);
    assert!(SENT.with_borrow(Vec::is_empty), "the server knows it already");
    assert!(!guild_read_state().guild_is_unread(Id(10)));
}

#[test]
fn read_on_another_computer() {
    begin();
    for id in 201..204 {
        comes(id, TEXT, 3, json!({"mentions": [user(1)]}));
    }
    acks(TEXT, 202, 1, false, "7");
    // As in the source: the number of unread ones is not known then, only that there are.
    assert_eq!(counts(TEXT), (true, 0, 1));
    assert_eq!(guild_read_state().mention_count_for_guild(Some(Id(10))), 1);
    acks(TEXT, 203, 0, false, "6");
    assert_eq!(counts(TEXT), (true, 0, 1), "an older version");
    acks(TEXT, 201, 3, false, "8");
    assert_eq!(read_states().ack_message_id(TEXT), Some(Id(202)), "never back");
    acks(TEXT, 203, 0, false, "9");
    assert_eq!(counts(TEXT), (false, 0, 0));
    assert!(!guild_read_state().guild_is_unread(Id(10)));
    acks(TEXT, 203, 2, false, "10");
    assert_eq!(counts(TEXT), (false, 0, 2), "only the mentions changed");
}

#[test]
fn marked_as_unread() {
    begin();
    loads(TEXT, &[198, 199, 200]);
    opens(TEXT);
    comes(201, TEXT, 3, json!({}));
    assert_eq!(read_states().ack_message_id(TEXT), Some(Id(201)));
    loads(TEXT, &[198, 199, 200, 201]);
    let work = crate::read_state::read_state_commands::mark_as_unread(TEXT, Id(200));
    in_background(async move { work.await.unwrap() });
    assert_eq!(SENT.take(), [(TEXT, Id(199))]);
    assert_eq!(counts(TEXT), (true, 2, 0));
    assert_eq!(read_states().get_oldest_unread_message_id(TEXT), Some(Id(200)));
    assert!(read_states().get(TEXT).acked_manually.get());
    // What comes now is not read, although the channel is open and at its end.
    assert!(!notification_auto_ack().is_automatic_ack_enabled(TEXT));
    comes(202, TEXT, 3, json!({}));
    assert_eq!(counts(TEXT), (true, 3, 0));
    read_states().handle_channel_ack_with_sticky_unread(TEXT);
    assert_eq!(counts(TEXT), (true, 3, 0));
    host::timers::pass(5000.0);
    assert!(SENT.with_borrow(Vec::is_empty), "what waited to be told is taken back");
    // Escape reads it.
    crate::read_state::read_state_commands::ack(TEXT, true, false);
    assert_eq!(counts(TEXT), (false, 0, 0));
    assert!(!read_states().get(TEXT).acked_manually.get());
    host::timers::pass(0.0);
    assert_eq!(SENT.take(), [(TEXT, Id(202))]);
}

#[test]
fn muted_channels_and_threads() {
    begin();
    comes(201, MUTED, 3, json!({}));
    assert_eq!(counts(MUTED), (true, 1, 0));
    assert!(!guild_read_state().guild_is_unread(Id(10)));
    assert!(guild_read_state().guild_unread_ignoring_mute(Id(10)));
    comes(202, MUTED, 3, json!({"mentions": [user(1)]}));
    assert_eq!(guild_read_state().mention_count_for_guild(Some(Id(10))), 1, "a mention counts all the same");
    assert!(!guild_read_state().guild_is_unread(Id(10)));

    // Threads: only a joined one makes the community unread, and `@everyone` counts only there.
    assert!(thread_memberships().is_member(THREAD) && !thread_memberships().is_member(POST));
    comes(201, POST, 3, json!({"mention_everyone": true}));
    assert_eq!(counts(POST), (true, 1, 0));
    assert!(!guild_read_state().guild_is_unread(Id(10)));
    comes(201, THREAD, 3, json!({"mention_everyone": true}));
    assert_eq!(counts(THREAD), (true, 1, 1));
    assert!(guild_read_state().guild_is_unread(Id(10)));
    assert_eq!(guild_read_state().mention_count_for_guild(Some(Id(10))), 2);
    acks(THREAD, 201, 0, false, "7");
    assert!(!guild_read_state().guild_is_unread(Id(10)));
    assert_eq!(guild_read_state().mention_count_for_guild(Some(Id(10))), 1);
}

#[test]
fn a_new_post_reads_its_forum() {
    begin();
    forum_read_state().begin_viewing(FORUM);
    let post: wire::Channel = read(json!({"id": "70", "type": 11, "guild_id": "10", "parent_id": "32", "owner_id": "3",
        "last_message_id": "70", "thread_metadata": {"archived": false}}));
    let record = channel_threads().upsert(&post, Some(Id(10)), false).unwrap();
    let mut forum = crate::channels().get_channel(FORUM).unwrap().to_wire();
    forum.last_message_id = wire::Field::Is(Id(70));
    rx::batch(|| {
        read_states().handle_channel_create(&post);
        read_states().handle_channel_create(&forum);
    });
    assert!(read_states().has_unread(FORUM) && guild_read_state().guild_is_unread(Id(10)));
    assert!(forum_read_state().is_new_post(&record));
    read_states().handle_channel_ack(Id(70), None, false, false);
    assert!(!read_states().has_unread(FORUM), "its only new post was read");
    assert!(forum_read_state().is_new_post(&record), "marked until the forum is left");
    assert!(!guild_read_state().guild_is_unread(Id(10)));
}

#[test]
fn counts_again_from_what_is_loaded() {
    begin();
    let state = read_states().get(TEXT);
    state.set_ack_message_id(Some(Id(195)));
    loads(TEXT, &[194, 195, 196, 197, 200]);
    assert_eq!((counts(TEXT), state.estimated.get()), ((true, 3, 0), false));
    assert_eq!(state.oldest_unread_message_id(), Some(Id(196)));
    assert_eq!(read_states().get_oldest_unread_jump_target_id(TEXT), Some(Id(196)));
    // The place where it was read is further up: at least so many.
    state.set_ack_message_id(Some(Id(100)));
    loads_as(TEXT, &[196, 197, 200], |loaded| loaded.has_more_before = true);
    assert_eq!((counts(TEXT), state.estimated.get()), ((true, 3, 0), true));
    assert_eq!(read_states().get_oldest_unread_jump_target_id(TEXT), Some(Id(100)));
    MESSAGES_IN_TEST.with_borrow_mut(|all| all.get_mut(&TEXT).unwrap().list.clear());
    MESSAGES_IN_TEST.with_borrow_mut(|all| all.get_mut(&TEXT).unwrap().has_more_before = false);
    MESSAGES_IN_TEST.with_borrow_mut(|all| all.get_mut(&TEXT).unwrap().buffered.pop());
    read_states().handle_message_delete(TEXT);
    assert_eq!((counts(TEXT), state.estimated.get()), ((true, 2, 0), false), "one was deleted");
}

#[test]
fn what_could_not_be_told_is_told_later() {
    begin();
    comes(201, TEXT, 3, json!({}));
    FAILS.set(true);
    read_states().handle_channel_ack(TEXT, None, true, false);
    host::timers::pass(0.0);
    assert_eq!(read_states().get(TEXT).in_flight_ack_message_id.get(), Some(Id(201)));
    FAILS.set(false);
    // Connecting again in between: the server still says 200, but what waits is newer.
    let states: Vec<wire::ReadState> = read(json!([{"id": "30", "last_message_id": "200", "mention_count": 0}]));
    host::timers::pass(4900.0);
    assert!(SENT.with_borrow(Vec::is_empty));
    let channel = crate::channels().get_channel(TEXT).unwrap().to_wire();
    read_states().handle_gateway_ready(&states, &[&channel]);
    assert_eq!(SENT.take(), [(TEXT, Id(201))]);
    assert_eq!(read_states().ack_message_id(TEXT), Some(Id(201)));
}

#[test]
fn a_deleted_channel_that_comes_back_stays_read() {
    begin();
    let channel = crate::channels().get_channel(TEXT).unwrap().to_wire();
    comes(201, TEXT, 3, json!({}));
    rx::batch(|| read_states().handle_channel_delete(&channel));
    assert!(read_states().get_if_exists(TEXT).is_none() && !guild_read_state().guild_is_unread(Id(10)));
    read_states().handle_channel_create(&channel);
    assert_eq!((read_states().ack_message_id(TEXT), counts(TEXT)), (Some(Id(200)), (false, 0, 0)));
    // A direct message is only put away.
    comes(201, DM, 3, json!({}));
    let dm = crate::channels().get_channel(DM).unwrap().to_wire();
    read_states().handle_channel_delete(&dm);
    assert_eq!(counts(DM), (true, 0, 1));
}
