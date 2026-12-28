// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::messaging::message_commands::{self as commands, SendMessageParams};
use crate::messaging::message_retry_utils::retry_failed_message;
use crate::messaging::message_submit_utils::{claim_message_attachments, create_optimistic_message, prepare_message_reference, MessageSubmitData};
use crate::messaging::tasks::settle;
use crate::{messaging_drafts, messaging_messages, message_reply, User};
use base::wire::{self, Field};
use host::http::{self, Outgoing, Reply};
use host::session::session;
use serde_json::{json, Value};

const CHANNEL: Id = Id(100);

fn wire_message(id: Id, nonce: Option<Id>, text: &str) -> Value {
    let nonce = nonce.map(|nonce| nonce.to_string());
    json!({"id": id.to_string(), "channel_id": "100", "author": {"id": "1", "username": "ann", "discriminator": "0001"}, "type": 0,
        "content": text, "timestamp": "2026-12-23T10:00:00Z", "nonce": nonce})
}

/// Signs in, counts requests, writes down the dialogs.
fn begin(answer: impl Fn(&Outgoing, usize) -> Reply + 'static) -> (Rc<RefCell<Vec<String>>>, Rc<RefCell<Vec<String>>>) {
    session().pretend(Id(1), "token");
    let (asked, dialogs) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
    let log = asked.clone();
    http::answer_with(move |out| {
        log.borrow_mut().push(format!("{:?} {}", out.method, out.path));
        let count = log.borrow().len();
        answer(out, count)
    });
    let shown = dialogs.clone();
    slots::MESSAGE_SEND_FAILED.fill(move |asked| shown.borrow_mut().push(format!("failed {:?}", asked.reason)));
    let shown = dialogs.clone();
    slots::MESSAGE_SEND_TOO_QUICK.fill(move |asked| shown.borrow_mut().push(format!("too quick {:?}", asked.retry_after)));
    let shown = dialogs.clone();
    slots::SLOWMODE_RATE_LIMITED.fill(move |seconds| shown.borrow_mut().push(format!("slowmode {seconds}")));
    (asked, dialogs)
}

fn write(nonce: Id, text: &'static str, referenced_message: Option<Rc<crate::Message>>, attachments: Vec<wire::Attachment>) {
    let user = User::new(&serde_json::from_value(json!({"id": "1", "username": "ann", "discriminator": "0001"})).unwrap());
    let data = MessageSubmitData {
        content: text.into(),
        channel_id: CHANNEL,
        nonce,
        current_user: Rc::new(user),
        referenced_message,
        reply_mentioning: None,
        poll: None,
    };
    commands::create_optimistic(CHANNEL, &create_optimistic_message(&data, attachments));
}

fn params(nonce: Id, text: &'static str) -> SendMessageParams {
    SendMessageParams { content: text.into(), nonce, ..Default::default() }
}

fn shown() -> Vec<(Id, Str, Str)> {
    let messages = messaging_messages().get_messages(CHANNEL).to_array();
    messages.iter().map(|message| (message.id, message.content.clone(), message.state.clone())).collect()
}

fn ready() {
    messaging_messages().handle_load_messages_success(CHANNEL, &Default::default());
}

#[test]
fn the_servers_message_takes_the_place_of_ours_whichever_way_it_comes_first() {
    let nonce = |out: &Outgoing| Id::parse(out.body.json().unwrap()["nonce"].as_str().unwrap());
    begin(move |out, _| Reply::of(200, wire_message(Id(9_000_000 + nonce(out).unwrap().0), nonce(out), "hi")));
    ready();
    write(Id(5_000_000), "hi", None, Vec::new());
    assert_eq!(shown(), [(Id(5_000_000), "hi".into(), "SENDING".into())]);
    commands::send(CHANNEL, params(Id(5_000_000), "hi"));
    settle();
    assert_eq!(shown(), [(Id(14_000_000), "hi".into(), "SENT".into())]);

    write(Id(6_000_000), "hi", None, Vec::new());
    let sent = commands::send(CHANNEL, params(Id(6_000_000), "hi"));
    let live = serde_json::from_value(wire_message(Id(15_000_000), Some(Id(6_000_000)), "hi")).unwrap();
    messaging_messages().handle_incoming_message(CHANNEL, &live);
    settle();
    assert_eq!(shown().iter().map(|(id, ..)| id.0).collect::<Vec<_>>(), [14_000_000, 15_000_000]);
    drop(sent);
}

#[test]
fn a_full_server_is_asked_again_twice_and_then_the_message_can_be_sent_again() {
    let busy = Rc::new(Cell::new(true));
    let is_busy = busy.clone();
    let (_, dialogs) = begin(move |_, _| match is_busy.get() {
        true => Reply::of(429, json!({"code": "RATE_LIMITED", "retry_after": 0.05})),
        false => Reply::of(200, wire_message(Id(9_000_000), Some(Id(5_000_000)), "hi")),
    });
    ready();
    write(Id(5_000_000), "hi", None, Vec::new());
    crate::messaging::tasks::spawn(async {
        let account_key = session().account_key();
        let payload = SendMessagePayload { account_key, channel_id: CHANNEL, nonce: Id(5_000_000), ..Default::default() };
        for _ in 0..2 {
            assert!(matches!(message_queue().handle_send(&payload).await, Completion::Retry(ms) if ms > 0.0));
            assert_eq!(&shown()[0].2[..], "SENDING");
        }
        assert!(matches!(message_queue().handle_send(&payload).await, Completion::Done(sent) if sent.is_err()));
    });
    settle();
    assert_eq!(&shown()[0].2[..], "FAILED");
    assert_eq!(*dialogs.borrow(), ["too quick Some(1.0)"]);
    busy.set(false);
    // `host::http` does not ask again before its time.
    host::timers::pass(2_000.0);
    let failed = messaging_messages().get_message(CHANNEL, Id(5_000_000)).unwrap();
    assert!(retry_failed_message(&failed).is_some());
    assert_eq!(&shown()[0].2[..], "SENDING");
    settle();
    assert_eq!(shown(), [(Id(9_000_000), "hi".into(), "SENT".into())]);
}

#[test]
fn a_line_holds_fifty_and_other_conversations_have_their_own() {
    let (_, dialogs) = begin(|_, _| Reply::of(500, json!({})));
    let failed = Rc::new(Cell::new(0));
    let enqueue = |channel_id: Id, nonce: u64| {
        let failed = failed.clone();
        let payload = SendMessagePayload { channel_id, nonce: Id(nonce), account_key: Some("nobody".into()), ..Default::default() };
        message_queue().enqueue(payload, move |sent| {
            if let Err(SendError::Other(_)) = sent {
                failed.set(failed.get() + 1);
            }
        });
    };
    (0..51).for_each(|nonce| enqueue(CHANNEL, nonce));
    assert!(message_queue().is_full(CHANNEL) && !message_queue().is_full(Id(101)));
    enqueue(Id(101), 60);
    assert_eq!((failed.get(), &dialogs.borrow()[..]), (1, &["failed None".to_string()][..]));
    settle();
    settle();
    assert!(!message_queue().is_full(CHANNEL));
}

#[test]
fn messages_behind_one_that_waits_are_handed_over_to_be_kept() {
    let kept = Rc::new(RefCell::new(Vec::new()));
    let texts = kept.clone();
    begin(move |out, _| {
        let body = out.body.json().unwrap();
        if out.url.contains("relay_in_line=1") {
            texts.borrow_mut().push(format!("{} {}", body["nonce"].as_str().unwrap(), body["content"].as_str().unwrap()));
            return Reply::of(204, Value::Null);
        }
        let nonce = Id::parse(body["nonce"].as_str().unwrap());
        Reply::of(200, wire_message(Id(9_000_000 + nonce.unwrap().0), nonce, body["content"].as_str().unwrap()))
    });
    ready();
    for (nonce, text) in [(5_000_000, "one"), (5_000_001, "two"), (5_000_002, "three")] {
        write(Id(nonce), text, None, Vec::new());
        commands::send(CHANNEL, params(Id(nonce), text));
    }
    settle();
    settle();
    assert_eq!(*kept.borrow(), ["5000001 two", "5000002 three"]);
    assert!(shown().iter().all(|(.., state)| state == "SENT"));
}

#[test]
fn five_messages_in_two_seconds() {
    let (_, dialogs) = begin(|_, _| Reply::of(500, json!({})));
    (0..5).for_each(|nonce| assert!(commands::reserve_send(CHANNEL, Id(nonce))));
    assert!(commands::reserve_send(CHANNEL, Id(4)));
    assert!(!commands::reserve_send(CHANNEL, Id(5)));
    assert_eq!(*dialogs.borrow(), ["too quick Some(3.0)"]);
    assert!(message_queue().consume_local_send_reservation(CHANNEL, Id(3)));
    assert!(!message_queue().consume_local_send_reservation(CHANNEL, Id(3)));
}

#[test]
fn refusals_are_told_where_they_help() {
    let (_, dialogs) = begin(|_, count| match count {
        1 => Reply::of(400, json!({"code": "RELAY_NO_KEYS", "message": "Bo has no keys yet."})),
        2 => Reply::of(400, json!({"code": "SLOWMODE_RATE_LIMITED", "retry_after": 7})),
        _ => Reply::of(403, json!({"code": "CANNOT_SEND_MESSAGES_TO_USER"})),
    });
    ready();
    for nonce in [5_000_000, 5_000_001, 5_000_002].map(Id) {
        write(nonce, "hi", None, Vec::new());
        commands::send(CHANNEL, params(nonce, "hi"));
        settle();
    }
    assert_eq!(*dialogs.borrow(), ["failed Some(\"Bo has no keys yet.\")", "slowmode 7"]);
    let shown = shown();
    assert!(shown[..3].iter().all(|(.., state)| state == "FAILED"));
    assert!(shown[3].1.ends_with("User settings > Privacy & safety > Communication."), "{}", shown[3].1);
}

#[test]
fn files_text_and_reply_come_back_when_they_do_not_arrive() {
    let (asked, dialogs) = begin(|_, _| Reply::of(500, json!({})));
    crate::messaging::tasks::spawn(async {
        let _ = host::storage::app().activate_scope(session().account_key().as_deref()).await;
    });
    ready();
    messaging_messages().handle_incoming_message(CHANNEL, &serde_json::from_value(wire_message(Id(7), None, "question")).unwrap());
    let referenced = messaging_messages().get_message(CHANNEL, Id(7));
    crate::messaging::tasks::spawn(async {
        cloud_upload().add_files(CHANNEL, vec![LocalFile { name: "a.bin".into(), size: 5.0, ..Default::default() }]).await;
    });
    settle();
    let reference = prepare_message_reference(CHANNEL, referenced.as_deref());
    let nonce = Id(5_000_000);
    claim_message_attachments(CHANNEL, nonce, "see", reference.clone(), Some(false));
    write(nonce, "see", referenced, vec![wire::Attachment { id: Id(0), filename: "a.bin".into(), ..Default::default() }]);
    // Without a browser there is no form to put the files in, which is a failure like any other.
    let payload = SendMessageParams { has_attachments: true, message_reference: reference, ..params(nonce, "see") };
    crate::messaging::tasks::spawn(async move {
        let prepared = message_queue().prepare_attachments_for_send(CHANNEL, payload.nonce, None).await.unwrap();
        assert_eq!((prepared.attachments[0].filename.as_deref(), prepared.files.len()), (Some("a.bin"), 1));
        assert_eq!(prepared.attachments[0].title, Field::Is("a.bin".into()));
    });
    settle();
    message_queue().handle_send_error(CHANNEL, nonce, &SendError::Other("x".into()), true);
    settle();
    assert_eq!(cloud_upload().get_textarea_attachments(CHANNEL).len(), 1);
    assert_eq!(cloud_upload().get_message_upload(nonce), None);
    let replying = message_reply().get_replying_message(CHANNEL).unwrap();
    assert_eq!((replying.message_id, replying.mentioning), (Id(7), false));
    assert_eq!((&messaging_drafts().get_draft(CHANNEL)[..], shown().len()), ("see", 1));
    assert_eq!((asked.borrow().len(), &dialogs.borrow()[..]), (0, &["failed None".to_string()][..]));
}

#[test]
fn nothing_of_the_account_before_is_sent() {
    let (asked, dialogs) = begin(|_, _| Reply::of(200, json!({})));
    commands::send(CHANNEL, params(Id(5), "hi"));
    session().pretend(Id(2), "other");
    settle();
    assert_eq!((asked.borrow().len(), dialogs.borrow().len()), (0, 0));
}

#[test]
fn files_leave_while_the_message_is_written_and_only_their_names_go_with_it() {
    let bodies = Rc::new(RefCell::new(Vec::new()));
    let log = bodies.clone();
    let (asked, _) = begin(move |out, _| {
        let last = out.url.rsplit('/').next().unwrap_or_default();
        let body = out.body.json().cloned().unwrap_or_default();
        match last {
            "attachments" => {
                let id = body["attachments"][0]["id"].clone();
                let part = |number: u32| json!({"part_number": number, "upload_url": format!("https://s.example/{number}")});
                Reply::of(200, json!({"attachments": [{"id": id, "upload_mode": "multipart", "filename": "a.bin", "upload_filename": "up/a",
                    "file_size": 15, "content_type": "a/b", "upload_id": "u", "part_size": 10, "parts": [part(1), part(2)]}]}))
            }
            "messages" => {
                log.borrow_mut().push(body);
                Reply::of(200, wire_message(Id(9_000_000), Some(Id(5_000_000)), "see"))
            }
            _ => Reply::of(200, json!({})),
        }
    });
    let mut snapshot = crate::app::runtime_config::RuntimeConfigSnapshot { api_endpoint: "https://relay.example/api".into(), api_code_version: 1, ..Default::default() };
    snapshot.features.presigned_attachment_uploads = true;
    crate::runtime_config().apply_snapshot(snapshot).unwrap();
    crate::privacy_preferences().set_preupload_message_attachments(true);
    crate::messaging::tasks::spawn(async {
        let added = cloud_upload().add_files(CHANNEL, vec![LocalFile { name: "a.bin".into(), size: 15.0, ..Default::default() }]).await;
        message_queue().start_textarea_attachment_uploads(CHANNEL, &added);
    });
    settle();
    assert_eq!(asked.borrow().len(), 4, "plan, two parts, complete");
    assert_eq!(cloud_upload().get_textarea_attachments(CHANNEL)[0].upload_progress, 100.0);
    let nonce = Id(5_000_000);
    claim_message_attachments(CHANNEL, nonce, "see", None, None);
    // `commands::send` first reads a setting that wants a browser.
    crate::messaging::tasks::spawn(async move {
        let prepared = message_queue().prepare_attachments_for_send(CHANNEL, nonce, None).await.unwrap();
        let account_key = session().account_key();
        let payload = SendMessagePayload {
            account_key,
            channel_id: CHANNEL,
            nonce,
            has_attachments: true,
            prepared_attachments: prepared.attachments,
            prepared_files: prepared.files,
            ..Default::default()
        };
        assert!(message_queue().send_immediately(&payload).await.is_ok());
    });
    settle();
    assert_eq!(asked.borrow().len(), 5);
    assert_eq!(bodies.borrow()[0]["attachments"][0]["upload_filename"], "up/a");
    assert_eq!(cloud_upload().get_message_upload(nonce), None);
    assert!(message_queue().textarea_attachment_uploads.borrow().is_empty());

    // Taken out of the composer again: nothing of it is kept.
    crate::messaging::tasks::spawn(async {
        let added = cloud_upload().add_files(CHANNEL, vec![LocalFile { name: "b.bin".into(), size: 15.0, ..Default::default() }]).await;
        message_queue().start_textarea_attachment_uploads(CHANNEL, &added);
        cloud_upload().remove_attachment(CHANNEL, added[0].id);
    });
    settle();
    assert!(message_queue().textarea_attachment_uploads.borrow().is_empty());
    assert!(message_queue().textarea_attachment_upload_disposers.borrow().is_empty());
}
