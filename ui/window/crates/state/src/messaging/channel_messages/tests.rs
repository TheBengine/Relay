// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use base::constants::channel_constants::message_states;
use std::ops::RangeInclusive;

fn message(id: u64) -> wire::Message {
    let author = wire::User { id: Id(1), ..Default::default() };
    wire::Message {
        id: Id(id),
        channel_id: Id(9),
        author: Field::Is(author),
        content: Field::Is("x".into()),
        timestamp: Field::Is(wire::When::from_ms(id as f64)),
        ..Default::default()
    }
}
fn sending(id: u64, content: &'static str) -> wire::Message {
    wire::Message {
        nonce: Field::Is(id.to_string().into()),
        state: Field::Is(message_states::SENDING.into()),
        content: Field::Is(content.into()),
        ..message(id)
    }
}
/// As the server gives them: the newest first.
fn page(ids: RangeInclusive<u64>) -> Vec<wire::Message> {
    ids.rev().map(message).collect()
}
fn loaded(ids: RangeInclusive<u64>, has_more_before: bool, has_more_after: bool) -> Rc<ChannelMessages> {
    let window_messages = &page(ids);
    ChannelMessages::new(Id(9)).apply_loaded_window(&LoadCompleteOptions {
        window_messages,
        has_more_before,
        has_more_after,
        ..Default::default()
    })
}
fn ends(messages: &ChannelMessages) -> (u64, u64, usize) {
    (messages.first().unwrap().id.0, messages.last().unwrap().id.0, messages.length())
}

#[test]
fn older_pages_push_the_newest_into_the_buffer_and_back() {
    let mut messages = loaded(1001..=1050, true, false);
    for from in [951, 901, 851, 801] {
        let window_messages = &page(from..=from + 49);
        let older = LoadCompleteOptions { window_messages, is_before: true, has_more_before: true, ..Default::default() };
        messages = messages.apply_loaded_window(&older);
    }
    // 250 are more than 200, so the oldest 100 stay.
    assert_eq!(ends(&messages), (801, 900, 100));
    assert!(messages.has_more_after && messages.has_newest_messages() && !messages.can_serve_newer_from(Id(899)));
    assert_eq!(messages.newest().unwrap().id, Id(1050));
    assert!(messages.can_serve_newer_from(Id(900)));
    let newer = messages.drain_buffered_side(false, 50);
    assert_eq!((ends(&newer), newer.has_more_after), ((801, 950, 150), true));
    let all = newer.drain_buffered_side(false, 50).drain_buffered_side(false, 50);
    assert_eq!((ends(&all), all.has_more_after), ((951, 1050, 100), false)); // 250 again: now the oldest go
    assert!(all.can_serve_older_from(Id(951)) && all.has_more_before);

    let edge = messages.jump_to_live_edge(50);
    assert_eq!((ends(&edge), edge.has_more_after, edge.has_more_before), ((1001, 1050, 50), false, true));
    assert!(edge.landed_at_live_edge && edge.jump_ticket == messages.jump_ticket + 1);
    assert!(edge.has(Id(801), true) && !edge.has(Id(801), false));
}

#[test]
fn arriving_messages() {
    let messages = loaded(1..=100, false, false);
    let next = messages.apply_incoming_message(&message(101), true);
    assert_eq!((ends(&next), next.has_more_before), ((2, 101, 100), true));
    let read_further_up = messages.apply_incoming_message(&message(101), false);
    assert_eq!((ends(&read_further_up), read_further_up.has_more_before), ((1, 101, 101), false));

    let in_history = messages.trim_newest(50);
    assert!(in_history.has_newest_messages());
    let same = in_history.apply_incoming_message(&message(101), false);
    assert!(Rc::ptr_eq(&same, &in_history));
    assert!(!same.has_newest_messages(), "the buffer lacks the new one, so the server has to be asked");
    assert!(same.newest().is_none());
}

#[test]
fn a_sent_message_takes_the_place_of_the_pending_one() {
    let pending = loaded(1..=3, false, false).apply_incoming_message(&sending(50, "hello"), true);
    assert!(pending.last().unwrap().is_sending());
    let other = pending.apply_incoming_message(&message(40), true);
    let mut answer = message(41);
    answer.nonce = Field::Is("50".into());
    let sent = other.apply_incoming_message(&answer, true);
    let ids: Vec<u64> = sent.messages().iter().map(|message| message.id.0).collect();
    assert_eq!(ids, [1, 2, 3, 41, 40]); // stays where it was written
    answer.author = Field::Is(wire::User { id: Id(2), ..Default::default() });
    assert_eq!(other.apply_incoming_message(&answer, true).length(), 6, "somebody else's nonce");
}

#[test]
fn loading_anew_keeps_what_is_not_sent() {
    let messages = loaded(1..=3, false, false);
    let messages = messages.apply_incoming_message(&sending(50, "a"), true).apply_incoming_message(&sending(51, "b"), true);
    let mut arrived = message(4);
    arrived.content = Field::Is("a".into());
    let window_messages = &[arrived, message(3)];
    let next = messages.apply_loaded_window(&LoadCompleteOptions { window_messages, ..Default::default() });
    let ids: Vec<u64> = next.messages().iter().map(|message| message.id.0).collect();
    assert_eq!(ids, [3, 4, 51]);
    assert!(Rc::ptr_eq(&next.get(Id(3)).unwrap(), &messages.get(Id(3)).unwrap()), "the same message stays the same");
    let jump = Some(JumpOptions { message_id: Some(Id(3)), return_to_message_id: Some(Id(1)), ..Default::default() });
    let window_messages = &[message(3)];
    let jumped = messages.apply_loaded_window(&LoadCompleteOptions { window_messages, jump, ..Default::default() });
    assert_eq!((jumped.length(), jumped.jump_return_channel_id, jumped.jump_highlight), (1, Some(Id(9)), false));
}

#[test]
fn a_cached_window_is_trusted_again_only_at_the_live_edge() {
    let window_messages = &page(1..=5);
    let cached = LoadCompleteOptions { window_messages, cached: true, has_more_after: true, ..Default::default() };
    let messages = ChannelMessages::new(Id(9)).apply_loaded_window(&cached);
    let window_messages = &page(6..=9);
    let newer = LoadCompleteOptions { window_messages, is_after: true, has_more_after: true, ..Default::default() };
    assert!(messages.apply_loaded_window(&newer).cached);
    assert!(!messages.apply_loaded_window(&LoadCompleteOptions { has_more_after: false, ..newer }).cached);
}

#[test]
fn only_fifty_channels_stay() {
    ChannelMessages::retain_channel(Id(1));
    for id in 1..=60 {
        ChannelMessages::get_or_create(Id(id));
        ChannelMessages::get_or_create(Id(2));
    }
    let there = |id| ChannelMessages::get_cached(Id(id)).is_some();
    assert!(there(1) && there(2) && there(60) && there(13) && !there(12));
    assert_eq!(ChannelMessages::all().len(), 50);
}
