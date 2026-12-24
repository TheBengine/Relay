// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::messaging::tasks::settle;
use base::wire::{PollAnswerCount, PollResults};
use host::http::Reply;
use host::session::session;
use std::rc::Rc;

const CHANNEL: Id = Id(100);

fn begin(message: Id, status: u16, code: &'static str) -> (Rc<RefCell<Vec<String>>>, Rc<RefCell<Vec<String>>>) {
    session().pretend(Id(1), "token");
    let (asked, told) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
    let (log, toasts) = (asked.clone(), told.clone());
    slots::TOAST.fill(move |toast| toasts.borrow_mut().push(toast.text.to_string()));
    http::answer_with(move |out| {
        log.borrow_mut().push(out.body.json().map(|body| body["answer_ids"].to_string()).unwrap_or_default());
        Reply::of(status, json!({ "code": code }))
    });
    let count = |id| PollAnswerCount { id, count: 4, ..Default::default() };
    let results = PollResults { answer_counts: vec![count(1), count(2)], ..Default::default() };
    message_poll_votes().hydrate_results(message, Some(&results));
    (asked, told)
}

fn counts(message: Id) -> Vec<(u32, u32)> {
    message_poll_votes().get_items(message).iter().map(|answer| (answer.id, answer.count)).collect()
}

#[test]
fn votes_go_one_after_the_other() {
    let message = Id(10);
    let (asked, _) = begin(message, 200, "");
    set_votes(CHANNEL, message, &[1, 1], false);
    set_votes(CHANNEL, message, &[1], false);
    set_votes(CHANNEL, message, &[2], false);
    assert_eq!(counts(message), [(1, 4), (2, 5)]);
    settle();
    assert_eq!(*asked.borrow(), ["[1]", "[2]"]);
    assert_eq!(message_poll_votes().get_voted_answer_ids(message), [2]);
    assert!(VOTES.with_borrow(HashMap::is_empty));
}

#[test]
fn a_refused_vote_is_taken_back() {
    let message = Id(20);
    let (_, told) = begin(message, 400, "POLL_EXPIRED");
    set_votes(CHANNEL, message, &[1], false);
    assert_eq!(counts(message), [(1, 5), (2, 4)]);
    settle();
    assert_eq!(counts(message), [(1, 4), (2, 4)]);
    assert_eq!(*told.borrow(), ["This poll has ended."]);
}
