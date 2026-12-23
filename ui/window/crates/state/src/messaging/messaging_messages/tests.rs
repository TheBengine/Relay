// SPDX-License-Identifier: AGPL-3.0-or-later

use super::commands::ASKED;
use super::*;
use crate::messaging::channel_messages::LoadCompleteOptions;
use crate::{message_reactions, users};
use base::wire::{self, Field};

const CHANNEL: Id = Id(100);

fn message(id: u64) -> wire::Message {
    let author = wire::User { id: Id(1), username: Field::Is("a".into()), ..Default::default() };
    wire::Message { id: Id(id), channel_id: CHANNEL, author: Field::Is(author), ..Default::default() }
}
fn load(ids: &[u64], cached: bool) {
    let window_messages = &ids.iter().rev().map(|id| message(*id)).collect::<Vec<_>>();
    let page = LoadCompleteOptions { window_messages, cached, ..Default::default() };
    messaging_messages().handle_load_messages_success(CHANNEL, &page);
}
fn ids() -> Vec<u64> {
    messaging_messages().get_messages(CHANNEL).messages().iter().map(|message| message.id.0).collect()
}
fn asked() -> Vec<(Id, Option<Id>)> {
    ASKED.with_borrow_mut(std::mem::take)
}
/// The conversation, with its newest message, and a connection.
fn begin(last_message_id: u64) {
    host::session::session().pretend(Id(7), "token");
    let channel = wire::Channel {
        id: CHANNEL,
        r#type: Field::Is(1),
        last_message_id: Field::Is(Id(last_message_id)),
        ..Default::default()
    };
    channels().handle_gateway_ready(&[&channel]);
    connection().connected.set(true);
}

#[test]
fn opening_a_channel() {
    begin(5);
    let store = messaging_messages();
    assert!(!store.handle_channel_select(Some(Id::ME), Some(CHANNEL), None));
    assert!(store.get_messages(CHANNEL).loading_more);
    assert!(!store.handle_channel_select(Some(Id::ME), Some(CHANNEL), None));
    assert_eq!(asked(), [(CHANNEL, None)], "asked once");
    load(&[4, 5], false);
    store.handle_channel_select(Some(Id::ME), Some(CHANNEL), None);
    assert!(asked().is_empty());

    store.handle_channel_select(Some(Id::ME), Some(CHANNEL), Some(Id(2)));
    assert_eq!(asked(), [(CHANNEL, Some(Id(2)))]);
    connection().connected.set(false);
    assert!(store.handle_channel_select(Some(Id::ME), Some(CHANNEL), Some(Id(3))), "waits for the connection");
    assert!(asked().is_empty());
}

#[test]
fn after_the_connection_was_away() {
    begin(5);
    let store = messaging_messages();
    load(&[4, 5], false);
    // It is not the one looked at: loaded anew when it is opened.
    store.handle_gateway_ready();
    let messages = store.get_messages(CHANNEL);
    assert!(!messages.ready && messages.length() == 2 && asked().is_empty());
    assert!(!store.handle_local_message(CHANNEL, &message(6)));

    load(&[4, 5], false);
    store.handle_passive_last_message_updates(&BTreeMap::from([(CHANNEL, Id(5))]));
    assert!(!store.get_messages(CHANNEL).cached);
    store.handle_passive_last_message_updates(&BTreeMap::from([(CHANNEL, Id(8))]));
    assert!(store.get_messages(CHANNEL).cached);
    begin(8);
    assert!(store.should_preload_latest_page(CHANNEL));
    store.handle_channel_select(Some(Id::ME), Some(CHANNEL), None);
    assert_eq!((ids(), asked().len()), (vec![], 1), "a window that is behind is thrown away");

    let generation = store.cache_generation();
    store.handle_session_invalidated();
    assert!(store.cache_generation() != generation && store.get_cached_messages(CHANNEL).is_none());
}

#[test]
fn messages_change_and_go() {
    begin(3);
    let store = messaging_messages();
    load(&[1, 2, 3], false);
    let version = store.version();
    let edit = wire::Message { id: Id(2), channel_id: CHANNEL, content: Field::Is("new".into()), ..Default::default() };
    assert!(store.handle_message_update(&edit) && store.version() != version);
    assert_eq!(store.get_message(CHANNEL, Id(2)).unwrap().content, "new");
    assert!(!store.handle_message_update(&wire::Message { id: Id(7), ..edit }));

    users().handle_user_update(&wire::User { id: Id(1), username: Field::Is("b".into()), ..Default::default() }, false);
    assert!(store.handle_user_update(&wire::User { id: Id(1), ..Default::default() }));
    assert_eq!(store.get_message(CHANNEL, Id(3)).unwrap().author.username, "b");

    let emoji = wire::ReactionEmoji { name: "x".into(), ..Default::default() };
    message_reactions().handle_reaction_add(Id(3), Id(4), &emoji, None);
    assert!(store.handle_reaction(CHANNEL, Id(3), Id(4), &emoji, false));
    assert!(!store.handle_reaction(CHANNEL, Id(3), Id(4), &emoji, true));
    assert_eq!(store.get_message(CHANNEL, Id(3)).unwrap().reactions().len(), 1);
    store.handle_remove_reaction_emoji(CHANNEL, Id(3), &emoji);
    assert!(store.get_message(CHANNEL, Id(3)).unwrap().reactions().is_empty());

    store.handle_message_reveal(CHANNEL, Some(Id(1)));
    assert!(store.handle_message_delete(Id(1), CHANNEL) && !store.handle_message_delete(Id(1), CHANNEL));
    assert_eq!((ids(), store.get_messages(CHANNEL).unblurred_message_id), (vec![2, 3], Some(Id(2))));
    assert!(store.handle_message_delete_bulk(&[Id(2), Id(9)], CHANNEL) && !store.handle_message_delete_bulk(&[Id(9)], CHANNEL));
    assert_eq!(ids(), [3]);
}
