// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::messaging::tasks::settle;
use base::wire::Reaction;
use host::http::Reply;
use host::session::session;
use host::timers::pass;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

const CHANNEL: Id = Id(100);

fn heart() -> ReactionEmoji {
    ReactionEmoji { name: "❤".into(), ..Default::default() }
}

/// The answers one after the other, the last of them again and again.
fn begin(answers: Vec<(u16, Value)>) -> Rc<RefCell<Vec<String>>> {
    session().pretend(Id(1), "token");
    let asked = Rc::new(RefCell::new(Vec::new()));
    let (log, answers) = (asked.clone(), RefCell::new(VecDeque::from(answers)));
    http::answer_with(move |out| {
        log.borrow_mut().push(format!("{:?} {}", out.method, out.url.split_once("/messages").map_or("", |(_, rest)| rest)));
        let mut answers = answers.borrow_mut();
        let (status, body) = if answers.len() > 1 { answers.pop_front() } else { answers.front().cloned() }.unwrap();
        Reply::of(status, body)
    });
    asked
}

/// How many, and whether this account is one of them.
fn shown(message: Id) -> Option<(u32, bool)> {
    message_reactions().get_message_reactions(message).first().map(|reaction| (reaction.count, reaction.me.or(false)))
}

#[test]
fn shown_at_once_and_kept() {
    let asked = begin(vec![(204, Value::Null)]);
    let message = Id(10);
    message_reactions().hydrate_message_reactions(message, &[Reaction { emoji: heart(), count: 2, ..Default::default() }]);
    add_reaction(CHANNEL, message, &heart());
    assert_eq!((shown(message), asked.borrow().len()), (Some((3, true)), 0));
    settle();
    assert_eq!(shown(message), Some((3, true)));
    assert_eq!(*asked.borrow(), ["Put /10/reactions/%E2%9D%A4/@me"]);
    remove_reaction(CHANNEL, message, &heart(), None);
    assert_eq!(shown(message), Some((2, false)));
    settle();
    let own = ReactionEmoji { id: Field::Is(Id(7)), name: "x".into(), ..Default::default() };
    remove_reaction(CHANNEL, message, &own, Some(Id(5)));
    settle();
    assert_eq!(asked.borrow()[1..], ["Delete /10/reactions/%E2%9D%A4/@me", "Delete /10/reactions/x%3A7/5"]);
}

#[test]
fn taken_back_when_refused() {
    let told = Rc::new(RefCell::new(Vec::new()));
    let (dialogs, toasts) = (told.clone(), told.clone());
    slots::ERROR_DIALOG.fill(move |dialog| dialogs.borrow_mut().push(dialog.title.to_string()));
    slots::TOAST.fill(move |toast| toasts.borrow_mut().push(toast.text.to_string()));
    let message = Id(20);
    begin(vec![(400, json!({"code": "MAX_REACTIONS"}))]);
    add_reaction(CHANNEL, message, &heart());
    assert_eq!(shown(message), Some((1, true)));
    settle();
    assert_eq!(shown(message), None);

    message_reactions().hydrate_message_reactions(message, &[Reaction { emoji: heart(), count: 2, me: Field::Is(true), ..Default::default() }]);
    begin(vec![(403, json!({"code": "COMMUNICATION_DISABLED"}))]);
    remove_reaction(CHANNEL, message, &heart(), None);
    assert_eq!(shown(message), Some((1, false)));
    settle();
    assert_eq!(shown(message), Some((2, true)));
    assert_eq!(*told.borrow(), ["Whoa, this is heavy", "You can't add new reactions while you're timed out."]);
}

#[test]
fn waits_when_asked_too_often() {
    let message = Id(30);
    let asked = begin(vec![(429, json!({"retry_after": 2.5})), (429, json!({})), (204, Value::Null)]);
    add_reaction(CHANNEL, message, &heart());
    settle();
    pass(2400.0);
    settle();
    assert_eq!((asked.borrow().len(), shown(message)), (1, Some((1, true))));
    pass(200.0);
    settle();
    assert_eq!(asked.borrow().len(), 2);
    // The second wait is two seconds, unless the server names a longer one.
    pass(1900.0);
    settle();
    assert_eq!(asked.borrow().len(), 2);
    pass(200.0);
    settle();
    assert_eq!((asked.borrow().len(), shown(message)), (3, Some((1, true))));
}

#[test]
fn gives_up_after_three_more() {
    let message = Id(40);
    let asked = begin(vec![(429, json!({}))]);
    add_reaction(CHANNEL, message, &heart());
    for ms in [0.0, 1000.0, 2000.0] {
        pass(ms);
        settle();
        assert_eq!(shown(message), Some((1, true)));
    }
    pass(4000.0);
    settle();
    assert_eq!((asked.borrow().len(), shown(message)), (4, None));
}

#[test]
fn people_page_by_page() {
    let message = Id(50);
    message_reactions().hydrate_message_reactions(message, &[Reaction { emoji: heart(), count: 3, ..Default::default() }]);
    let page = |id: &str, more: bool| json!({"items": [{"id": id, "username": "a"}], "has_more": more, "next_after": more.then_some(id)});
    let asked = begin(vec![(200, page("5", true)), (200, page("6", false))]);
    spawn(async move {
        let options = CountedSetUsersFetchOptions { limit: Some(1), ..Default::default() };
        assert_eq!(get_reactions(CHANNEL, message, &heart(), options).await.unwrap().len(), 1);
        load_more_reactions(CHANNEL, message, &heart(), None).await;
        load_more_reactions(CHANNEL, message, &heart(), None).await;
    });
    settle();
    let users = message_reactions().get_reactions(message, &heart());
    assert_eq!(users.iter().map(|user| user.id).collect::<Vec<_>>(), [Id(5), Id(6)]);
    let start = "Get /50/reactions/%E2%9D%A4/users";
    assert_eq!(*asked.borrow(), [format!("{start}?limit=1"), format!("{start}?limit=100&after=5")]);
}
