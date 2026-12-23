// SPDX-License-Identifier: AGPL-3.0-or-later

//! The records against what a real server sent (`base/fixtures/start.json`).

use base::wire::{self, Field};
use base::Id;
use serde_json::Value;
use state::{Channel, Guild, Message, User};

fn start() -> Value {
    serde_json::from_str(include_str!("../../base/fixtures/start.json")).unwrap()
}
fn ready() -> Value {
    let events = start();
    let ready = events["events"].as_array().unwrap().iter().find(|event| event["t"] == "READY").unwrap().clone();
    ready["d"].clone()
}

#[test]
fn a_record_written_and_read_again_is_the_same() {
    let ready = ready();
    for guild in ready["guilds"].as_array().unwrap() {
        let guild: wire::GuildReady = serde_json::from_value(guild.clone()).unwrap();
        let record = Guild::from_ready(&guild);
        assert_eq!(record, Guild::new(&record.to_wire()));
        assert_eq!(record.roles.len(), guild.roles.value().unwrap().len());
        for channel in guild.channels.value().unwrap() {
            let record = Channel::new(channel);
            assert!(record.equals(&record.with_updates(&wire::Channel::default())), "{record:?}");
            let renamed = record.with_updates(&wire::Channel { name: Field::Is("new".into()), topic: Field::Null, ..Default::default() });
            assert_eq!((renamed.name.as_deref(), &renamed.topic, renamed.id), (Some("new"), &None, record.id));
        }
    }
    for message in start()["messages"].as_array().unwrap() {
        let message: wire::Message = serde_json::from_value(message.clone()).unwrap();
        let record = Message::new(&message);
        assert_eq!(record, record.with_updates(&wire::Message::default()));
        assert_eq!(record.embeds, Message::new(&message).embeds, "the same embed keeps its id");
    }
}

#[test]
fn a_user_forgets_only_when_asked() {
    let user = User::new(&serde_json::from_str(r#"{"id":"1","username":"a","bio":"b","banner":null,"traits":["x","","x"]}"#).unwrap());
    let other: wire::User = serde_json::from_str(r#"{"id":"1","global_name":"A"}"#).unwrap();
    assert_eq!((user.traits.len(), &user.banner, &user.pronouns), (1, &Field::Null, &Field::Absent));
    let kept = user.with_updates(&other, false);
    assert_eq!((kept.bio.cloned().as_deref(), kept.display_name().as_str(), kept.traits.len()), (Some("b"), "A", 1));
    let cleared = user.with_updates(&other, true);
    assert_eq!((&cleared.bio, cleared.username.as_str(), cleared.traits.len()), (&Field::Absent, "a", 0));
    assert_eq!(User::new(&user.to_wire()), user);
    assert_eq!(user.id, Id(1));
}
