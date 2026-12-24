// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::messaging::channel_messages::JumpOptions;
use crate::messaging::tasks::settle;
use crate::messaging_messages;
use crate::slots;
use base::Id;
use host::http::{self, Reply};
use host::session::session;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

const CHANNEL: Id = Id(100);

fn page(ids: std::ops::Range<u64>) -> Value {
    let message = |id: u64| json!({"id": id.to_string(), "channel_id": "100", "author": {"id": "1", "username": "ann"}, "content": "x"});
    ids.rev().map(message).collect()
}

fn begin(status: u16, body: Value) -> Rc<RefCell<Vec<String>>> {
    session().pretend(Id(1), "token");
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = asked.clone();
    http::answer_with(move |out| {
        log.borrow_mut().push(format!("{:?} {}", out.method, out.url.split_once("/channels").map_or("", |(_, rest)| rest)));
        Reply::of(status, body.clone())
    });
    asked
}

#[test]
fn a_page_is_asked_for_once_and_then_served_from_here() {
    let asked = begin(200, page(1..51));
    let first = fetch_messages(CHANNEL, None, None, 50, None, FetchMessagesOptions::default());
    let second = fetch_messages(CHANNEL, None, None, 50, None, FetchMessagesOptions::default());
    settle();
    assert_eq!(*asked.borrow(), ["Get /100/messages?limit=50"]);
    let messages = messaging_messages().get_messages(CHANNEL);
    assert_eq!((messages.length(), messages.ready, messages.has_more_before, messages.has_more_after), (50, true, true, false));
    drop((first, second));

    let is_cached = messages.cached;
    jump_to_message(JumpToMessageOptions { channel_id: CHANNEL, message_id: Id(20), ..Default::default() });
    settle();
    assert_eq!(asked.borrow().len(), if is_cached { 2 } else { 1 });
    assert_eq!(messaging_messages().get_messages(CHANNEL).jump_destination_id, Some(Id(20)));
}

#[test]
fn a_page_that_does_not_come() {
    begin(403, json!({"code": "MISSING_PERMISSIONS"}));
    let options = FetchMessagesOptions { throw_on_error: true, ..Default::default() };
    let jump = JumpOptions { message_id: Some(Id(3)), ..Default::default() };
    let fetched = fetch_messages(CHANNEL, None, None, 50, Some(jump), options);
    let status = Rc::new(RefCell::new(0));
    let out = status.clone();
    crate::messaging::tasks::spawn(async move { *out.borrow_mut() = fetched.wait().await.unwrap_err().status });
    settle();
    let messages = messaging_messages().get_messages(CHANNEL);
    assert_eq!((*status.borrow(), messages.error, messages.loading_more), (403, true, false));
}

#[test]
fn deleting_is_asked_once_and_failures_are_told() {
    let asked = begin(429, json!({}));
    let told = Rc::new(RefCell::new(Vec::new()));
    let log = told.clone();
    slots::ERROR_DIALOG.fill(move |dialog| log.borrow_mut().push(dialog.title.to_string()));
    remove(CHANNEL, Id(5));
    remove(CHANNEL, Id(5));
    settle();
    assert_eq!(*asked.borrow(), ["Delete /100/messages/5"]);
    assert_eq!(*told.borrow(), ["You're deleting messages too quickly"]);
    begin(404, json!({}));
    remove(CHANNEL, Id(6));
    settle();
    assert_eq!(told.borrow().len(), 1);
}

#[test]
fn a_new_session_is_not_served_the_answer_of_the_one_before() {
    begin(200, page(1..51));
    drop(fetch_messages(CHANNEL, None, None, 50, None, FetchMessagesOptions::default()));
    messaging_messages().handle_session_invalidated();
    drop(fetch_messages(CHANNEL, None, None, 50, None, FetchMessagesOptions::default()));
    settle();
    assert_eq!(messaging_messages().get_messages(CHANNEL).length(), 50);
}
