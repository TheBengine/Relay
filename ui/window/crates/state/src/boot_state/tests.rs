// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use host::gateway::{dispatch, Event};
use serde_json::{json, Value};

const ALEX: Id = Id(1585189362553847809);
const COMMONS: Id = Id(1585189362553847808);
const GENERAL: Id = Id(1585189362553847810);

/// What was kept is the same after it was put back, and the server's own answer may follow.
#[test]
fn a_visit_is_kept_and_put_back() {
    let fixture: Value = serde_json::from_str(include_str!("../../../base/fixtures/start.json")).unwrap();
    host::session::session().pretend(ALEX, "token");
    let key = session().account_key().unwrap();
    start();
    crate::live::start();
    let tell = |name: &str, data: Value| dispatch(&Event::read(name, &data.to_string()).unwrap());
    for event in fixture["events"].as_array().unwrap() {
        tell(event["t"].as_str().unwrap(), event["d"].clone());
    }
    tell("GUILD_UPDATE", json!({"id": COMMONS, "name": "Renamed", "owner_id": ALEX}));
    let roles_before = guilds().get_guild(COMMONS).unwrap().roles.len();
    let ready = shell::capture(&FxHashSet::default()).unwrap();
    let text = serde_json::to_string(&ready).unwrap();
    let ready: Ready = serde_json::from_str(&text).unwrap();
    assert_eq!(ready.guilds[0].channels.value().unwrap().len(), 11);
    let reads = |id: Id| (read_states().ack_message_id(id), read_states().last_message_id(id), read_states().get_mention_count(id));
    let read = reads(GENERAL);
    let friends = relationships().get_relationships().len();
    let members = guild_members().get_members(COMMONS).len();

    fill_stores(&key, &Rc::new(ready));
    let guild = guilds().get_guild(COMMONS).unwrap();
    assert_eq!((guild.name.as_str(), guild.roles.len()), ("Renamed", roles_before));
    assert_eq!(guild_members().get_members(COMMONS).len(), members);
    assert_eq!(reads(GENERAL), read);
    assert!(users().current_user().is_some());
    assert_eq!(relationships().get_relationships().len(), friends);
}
