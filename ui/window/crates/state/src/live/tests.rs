// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a real server sent (`base/fixtures/start.json`), on its real way into the stores.

use crate::live::{on_news, News};
use crate::permissions::permission::On;
use crate::*;
use base::{Id, Permissions as P};
use host::gateway::{dispatch, Event};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

const ALEX: Id = Id(1585189362553847809);
const MIRA: Id = Id(1585189362553847830);
const JONAS: Id = Id(1585189362553847829);
const COMMONS: Id = Id(1585189362553847808);
const GENERAL: Id = Id(1585189362553847810);
const DIRECT: Id = Id(1585189388273319936);

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../base/fixtures/start.json")).unwrap()
}
fn tell(name: &str, data: Value) {
    dispatch(&Event::read(name, &data.to_string()).unwrap());
}

/// Alex is signed in and the server has said everything it says at the start.
fn begin() {
    host::session::session().pretend(ALEX, "token");
    crate::live::start();
    for event in fixture()["events"].as_array().unwrap() {
        tell(event["t"].as_str().unwrap(), event["d"].clone());
    }
}

#[test]
fn a_start_fills_the_stores() {
    let news = Rc::new(RefCell::new(Vec::new()));
    let heard = news.clone();
    on_news(move |news| heard.borrow_mut().push(format!("{news:?}").split(['(', ' ']).next().unwrap().to_string()));
    begin();
    assert!(initialization().is_ready());

    let guild = guilds().get_guild(COMMONS).unwrap();
    assert_eq!((guild.name.as_str(), guild.roles.len(), guilds().get_guilds().len()), ("The Commons", 6, 1));
    // Three threads stand among the eleven channels.
    assert_eq!(channels().get_guild_channels(COMMONS).iter().filter(|channel| !channel.is_thread()).count(), 11);
    assert_eq!(channels().get_channel(GENERAL).unwrap().name.as_deref(), Some("general"));
    assert_eq!(channels().get_private_channels().iter().map(|channel| channel.id).collect::<Vec<_>>(), [DIRECT]);

    assert_eq!(users().current_user().unwrap().username.as_str(), "Alex");
    assert_eq!(users().get_user(MIRA).unwrap().username.as_str(), "Mira");
    assert_eq!(guild_members().get_members(COMMONS).len(), 5);
    assert!(guild_members().get_member(COMMONS, ALEX).is_some());
    assert_eq!(guild_count().get_counts(COMMONS).unwrap().member_count, 5);
    assert_eq!(presence().get_status(JONAS).as_str(), "online");
    assert_eq!(relationships().get_relationship(MIRA).unwrap().kind, 1);

    assert!(user_settings().is_hydrated());
    assert_eq!(user_settings().locale().as_str(), "en-GB");
    assert!(permission().can(P::VIEW_CHANNEL | P::SEND_MESSAGES, On::Channel(GENERAL)));

    let news = news.borrow();
    assert_eq!(news.iter().filter(|name| *name == "Ready").count(), 1, "{news:?}");
    assert!(news.iter().any(|name| name == "GuildCreated"), "GUILD_SYNC brings the voice states too");
}

#[test]
fn what_is_selected_follows_the_address() {
    begin();
    crate::navigation::selected_guild::start();
    let params = crate::navigation::navigation::RouteParams { guild_id: Some(COMMONS), channel_id: Some(GENERAL), ..Default::default() };
    navigation().update_from_router(Default::default(), params);
    assert_eq!(selected_guild().selected_guild_id(), Some(COMMONS));
    assert_eq!(selected_channel().current_channel_id(), Some(GENERAL));
}

#[test]
fn small_events_change_what_is_there() {
    begin();
    tell("CHANNEL_UPDATE", json!({"id": GENERAL, "guild_id": COMMONS, "type": 0, "name": "lobby"}));
    let general = channels().get_channel(GENERAL).unwrap();
    assert_eq!((general.name.as_deref(), general.topic.as_deref()), (Some("lobby"), Some("The place for everything")));

    tell("GUILD_MEMBER_REMOVE", json!({"guild_id": COMMONS, "user": {"id": JONAS, "username": "Jonas"}}));
    assert!(guild_members().get_member(COMMONS, JONAS).is_none());

    let new = Id(1585189999999999999);
    tell("CHANNEL_CREATE", json!({"id": new, "guild_id": COMMONS, "type": 0, "name": "new"}));
    assert!(permission().can(P::VIEW_CHANNEL, On::Channel(new)));
    tell("CHANNEL_DELETE", json!({"id": new, "guild_id": COMMONS, "type": 0}));
    assert!(channels().get_channel(new).is_none());

    tell("USER_UPDATE", json!({"id": MIRA, "username": "Mira", "global_name": "Mira M."}));
    assert_eq!(users().get_user(MIRA).unwrap().global_name.as_deref(), Some("Mira M."));

    // Not there for the moment: out of the list, but nobody left it.
    tell("GUILD_CREATE", json!({"id": COMMONS, "unavailable": true}));
    assert!(guilds().get_guild(COMMONS).is_none());
    assert!(channels().get_guild_channels(COMMONS).is_empty());
}

#[test]
fn messages_marks_and_reactions() {
    begin();
    // What READY counted stays; the messages themselves are from before Alex joined, so they are not new.
    assert_eq!((read_states().get_mention_count(GENERAL), read_states().has_unread(GENERAL)), (1, false));
    messaging_messages().handle_channel_select(Some(COMMONS), Some(GENERAL), None);
    let known: Vec<base::wire::Message> = serde_json::from_value(fixture()["messages"].clone()).unwrap();
    let page = crate::messaging::channel_messages::LoadCompleteOptions { window_messages: &known, ..Default::default() };
    messaging_messages().handle_load_messages_success(GENERAL, &page);
    assert_eq!(messaging_messages().get_messages(GENERAL).length(), 15);

    let author = json!({"id": MIRA, "username": "Mira", "discriminator": "0000"});
    let id = Id::at(base::time::now());
    let message = json!({"id": id, "channel_id": GENERAL, "guild_id": COMMONS, "type": 0, "content": "Hello", "author": author,
        "timestamp": "2026-12-23T10:00:00.000Z", "mentions": [{"id": ALEX, "username": "Alex"}]});
    tell("MESSAGE_CREATE", message.clone());
    let kept = || messaging_messages().get_message(GENERAL, id);
    assert_eq!(kept().unwrap().content.as_str(), "Hello");
    assert_eq!(read_states().get_mention_count(GENERAL), 2);
    assert_eq!((read_states().last_message_id(GENERAL), read_states().has_unread(GENERAL)), (Some(id), true));

    let mut edited = message.clone();
    edited["content"] = json!("Hello there");
    tell("MESSAGE_UPDATE", edited);
    assert_eq!(kept().unwrap().content.as_str(), "Hello there");

    let reaction = |user: Id| json!({"channel_id": GENERAL, "message_id": id, "user_id": user, "emoji": {"name": "👍"}, "guild_id": COMMONS});
    tell("MESSAGE_REACTION_ADD", reaction(ALEX));
    tell("MESSAGE_REACTION_ADD", reaction(JONAS));
    let counts = || message_reactions().get_message_reactions(id).iter().map(|r| (r.count, r.me.or(false))).collect::<Vec<_>>();
    assert_eq!(counts(), [(2, true)]);
    tell("MESSAGE_REACTION_REMOVE", reaction(ALEX));
    assert_eq!(counts(), [(1, false)]);

    tell("MESSAGE_ACK", json!({"channel_id": GENERAL, "message_id": id, "mention_count": 0, "version": "1"}));
    assert_eq!((read_states().get_mention_count(GENERAL), read_states().has_unread(GENERAL)), (0, false));
    tell("MESSAGE_DELETE", json!({"channel_id": GENERAL, "id": id}));
    assert!(kept().is_none());
}
