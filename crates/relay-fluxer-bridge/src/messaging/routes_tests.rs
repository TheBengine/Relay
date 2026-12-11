use super::*;
use crate::ids::IdMap;
use crate::messaging::message::tests::person;
use relay_protocol::UserProfile;

struct Fixture {
    _dir: tempfile::TempDir,
    ids: IdMap,
    channel: String,
    dm: String,
    message: String,
    bob: String,
    me: String,
}

struct Dir;

impl Directory for Dir {
    fn own_user_id(&self, server_id: &str) -> Option<String> {
        (server_id == "srv").then(|| "u-me".into())
    }
    fn member(&self, server_id: &str, user_id: &str) -> Option<User> {
        if server_id != "srv" {
            return None;
        }
        match user_id {
            "u-me" => Some(person("u-me", "me")),
            "u-bob" => Some(User {
                id: "u-bob".into(),
                username: "bob".into(),
                role: "member".into(),
                profile: UserProfile::default(),
            }),
            _ => None,
        }
    }
    fn channel_name(&self, server_id: &str, channel_id: &str) -> Option<String> {
        (server_id == "srv" && channel_id == "c-general").then(|| "general".into())
    }
    fn upload_limit(&self, _: &str) -> Option<u64> {
        Some(1_000)
    }
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let mut ids = IdMap::open(dir.path()).unwrap();
    let at = 1_796_990_400_000;
    let channel = Ids::snowflake(&mut ids, Kind::Channel, "srv/c-general", at);
    let dm = Ids::snowflake(&mut ids, Kind::DmChannel, "srv/u-bob", at);
    let message = Ids::snowflake(&mut ids, Kind::Message, "srv/m1", at);
    let bob = Ids::snowflake(&mut ids, Kind::User, "srv/u-bob", at);
    let me = Ids::snowflake(&mut ids, Kind::User, OWN_USER_KEY, at);
    Fixture {
        _dir: dir,
        ids,
        channel,
        dm,
        message,
        bob,
        me,
    }
}

fn request(method: &str, path: &str, body: Value) -> Request {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    Request {
        method: method.into(),
        path: path.into(),
        query: query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                (k.to_owned(), v.to_owned())
            })
            .collect(),
        body,
        raw: Vec::new(),
    }
}

fn plan(f: &Fixture, method: &str, path: &str, body: Value) -> Plan {
    route(&request(method, path, body), &f.ids, &Dir).expect("route is ours")
}

fn general(f: &Fixture) -> Conversation {
    Conversation {
        server_id: "srv".into(),
        kind: ConversationKind::Channel("c-general".into()),
        fluxer_id: f.channel.clone(),
    }
}

fn status(plan: Plan) -> u16 {
    match plan {
        Plan::Now(response) => response.status,
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[test]
fn other_prefixes_are_not_ours() {
    let f = fixture();
    assert_eq!(
        route(&request("GET", "/users/@me", Value::Null), &f.ids, &Dir),
        None
    );
    assert_eq!(
        route(
            &request("GET", "/channels/1/webhooks", Value::Null),
            &f.ids,
            &Dir
        ),
        None
    );
    assert_eq!(
        route(
            &request("PATCH", &format!("/channels/{}", f.channel), Value::Null),
            &f.ids,
            &Dir
        ),
        None
    );
    assert_eq!(
        route(
            &request(
                "POST",
                &format!("/channels/{}/threads", f.channel),
                Value::Null
            ),
            &f.ids,
            &Dir
        ),
        None
    );
    assert_eq!(
        status(plan(&f, "GET", "/channels/999/messages", Value::Null)),
        404
    );
}

#[test]
fn channel_and_dm_ids_become_relay_conversations() {
    let f = fixture();
    assert_eq!(conversation(&f.ids, &f.channel), Some(general(&f)));
    assert_eq!(
        conversation(&f.ids, &f.dm).unwrap().kind,
        ConversationKind::Direct("u-bob".into())
    );
    assert_eq!(
        conversation(&f.ids, &f.message),
        None,
        "a message id is not a channel"
    );
}

#[test]
fn history_pages_by_relay_message_ids() {
    let f = fixture();
    let path = |q: &str| format!("/channels/{}/messages{q}", f.channel);
    assert_eq!(
        plan(&f, "GET", &path("?limit=500"), Value::Null),
        Plan::History {
            conversation: general(&f),
            page: Page::Newest,
            limit: 100
        }
    );
    assert_eq!(
        plan(
            &f,
            "GET",
            &path(&format!("?before={}", f.message)),
            Value::Null
        ),
        Plan::History {
            conversation: general(&f),
            page: Page::Before("m1".into()),
            limit: 50
        }
    );
    assert_eq!(
        plan(
            &f,
            "GET",
            &path(&format!("?after={}&limit=0", f.message)),
            Value::Null
        ),
        Plan::History {
            conversation: general(&f),
            page: Page::After("m1".into()),
            limit: 1
        }
    );
    assert_eq!(
        plan(
            &f,
            "GET",
            &path(&format!("?around={}&before=1", f.message)),
            Value::Null
        ),
        Plan::History {
            conversation: general(&f),
            page: Page::Around("m1".into()),
            limit: 50
        }
    );
    assert_eq!(
        plan(&f, "GET", &path("?before=12345"), Value::Null),
        Plan::Now(Response::ok(json!([])))
    );
}

#[test]
fn sending_turns_tokens_into_relay_text_and_keeps_the_nonce() {
    let f = fixture();
    let body = json!({
        "content": format!("hi <@{}> and <@{}> in <#{}>", f.bob, f.me, f.channel),
        "nonce": "n-1",
        "message_reference": {"message_id": f.message},
        "attachments": [{"id": "0", "filename": "a.png", "upload_filename": "op-1"}],
    });
    assert_eq!(
        plan(
            &f,
            "POST",
            &format!("/channels/{}/messages", f.channel),
            body
        ),
        Plan::Send {
            conversation: general(&f),
            content: "hi @bob and @me in #general".into(),
            mentions: vec!["u-bob".into(), "u-me".into()],
            reply_to: Some("m1".into()),
            nonce: "n-1".into(),
            uploads: vec!["op-1".into()],
        }
    );
}

#[test]
fn sending_a_poll_writes_relays_poll_content() {
    let f = fixture();
    let body = json!({"poll": {"question": {"text": "Q"}, "answers": [{"poll_media": {"text": "A"}}, {"poll_media": {"text": "B"}}]}, "nonce": "n"});
    let Plan::Send {
        content, mentions, ..
    } = plan(
        &f,
        "POST",
        &format!("/channels/{}/messages", f.channel),
        body,
    )
    else {
        panic!("send");
    };
    assert_eq!(
        content,
        r#"relay-poll:v1:{"question":"Q","options":["A","B"],"multiple":false}"#
    );
    assert!(mentions.is_empty());
}

#[test]
fn sends_relay_cannot_carry_are_refused_clearly() {
    let f = fixture();
    let path = format!("/channels/{}/messages", f.channel);
    for body in [
        json!({"content": "  "}),
        json!({"content": "hi", "tts": true}),
        json!({"content": "x".repeat(4001)}),
        json!({"content": "relay-poll:v1:{}"}),
        json!({"content": "hi", "message_reference": {"message_id": "424242"}}),
        json!({"poll": {"question": {"text": "Q"}, "answers": [{"poll_media": {"text": "A"}}]}}),
    ] {
        assert_eq!(status(plan(&f, "POST", &path, body.clone())), 400, "{body}");
    }
    assert_eq!(
        status(plan(&f, "POST", &path, json!({"sticker_ids": ["1"]}))),
        404
    );
}

#[test]
fn edit_delete_and_get_use_relay_ids() {
    let f = fixture();
    let path = format!("/channels/{}/messages/{}", f.channel, f.message);
    assert_eq!(
        plan(
            &f,
            "PATCH",
            &path,
            json!({"content": format!("now <@{}>", f.bob)})
        ),
        Plan::Edit {
            conversation: general(&f),
            message_id: "m1".into(),
            content: "now @bob".into()
        }
    );
    assert_eq!(
        plan(&f, "DELETE", &path, Value::Null),
        Plan::Delete {
            conversation: general(&f),
            message_id: "m1".into()
        }
    );
    assert_eq!(
        plan(&f, "GET", &path, Value::Null),
        Plan::GetMessage {
            conversation: general(&f),
            message_id: "m1".into()
        }
    );
    assert_eq!(
        status(plan(&f, "PATCH", &path, json!({"attachments": []}))),
        404
    );
    assert_eq!(
        status(plan(&f, "PATCH", &path, json!({"content": ""}))),
        400
    );
    assert_eq!(
        status(plan(
            &f,
            "DELETE",
            &format!("/channels/{}/messages/77", f.channel),
            Value::Null
        )),
        404
    );
}

#[test]
fn reactions_decode_the_emoji_and_refuse_poll_votes() {
    let f = fixture();
    let base = format!("/channels/{}/messages/{}/reactions", f.channel, f.message);
    assert_eq!(
        plan(&f, "PUT", &format!("{base}/%F0%9F%91%8D/@me"), Value::Null),
        Plan::React {
            conversation: general(&f),
            message_id: "m1".into(),
            emoji: "👍".into(),
            active: true
        }
    );
    assert_eq!(
        plan(
            &f,
            "DELETE",
            &format!("{base}/%F0%9F%91%8D/@me"),
            Value::Null
        ),
        Plan::React {
            conversation: general(&f),
            message_id: "m1".into(),
            emoji: "👍".into(),
            active: false
        }
    );
    assert_eq!(
        plan(&f, "GET", &format!("{base}/%F0%9F%91%8D"), Value::Null),
        Plan::ReactionUsers {
            conversation: general(&f),
            message_id: "m1".into(),
            emoji: "👍".into()
        }
    );
    assert_eq!(
        status(plan(
            &f,
            "PUT",
            &format!("{base}/relay-poll-vote%3A0/@me"),
            Value::Null
        )),
        400
    );
    assert_eq!(
        status(plan(
            &f,
            "PUT",
            &format!("{base}/party%3A123/@me"),
            Value::Null
        )),
        400
    );
    assert_eq!(
        status(plan(&f, "PUT", &format!("{base}/%ZZ/@me"), Value::Null)),
        400
    );
    assert_eq!(
        status(plan(
            &f,
            "DELETE",
            &format!("{base}/%F0%9F%91%8D/{}", f.bob),
            Value::Null
        )),
        404
    );
    assert_eq!(status(plan(&f, "DELETE", &base, Value::Null)), 404);
}

#[test]
fn polls_pins_and_typing() {
    let f = fixture();
    let c = &f.channel;
    assert_eq!(
        plan(
            &f,
            "PUT",
            &format!("/channels/{c}/polls/{}/answers/@me", f.message),
            json!({"answer_ids": [1, "3"]})
        ),
        Plan::Vote {
            conversation: general(&f),
            message_id: "m1".into(),
            answer_ids: vec![1, 3]
        }
    );
    assert_eq!(
        plan(
            &f,
            "GET",
            &format!("/channels/{c}/polls/{}/answers/2", f.message),
            Value::Null
        ),
        Plan::PollVoters {
            conversation: general(&f),
            message_id: "m1".into(),
            answer_id: 2
        }
    );
    assert_eq!(
        status(plan(
            &f,
            "POST",
            &format!("/channels/{c}/polls/{}/expire", f.message),
            Value::Null
        )),
        404
    );
    assert_eq!(
        plan(
            &f,
            "GET",
            &format!("/channels/{c}/messages/pins"),
            Value::Null
        ),
        Plan::Pins {
            conversation: general(&f)
        }
    );
    assert_eq!(
        plan(
            &f,
            "PUT",
            &format!("/channels/{c}/pins/{}", f.message),
            Value::Null
        ),
        Plan::Pin {
            conversation: general(&f),
            message_id: "m1".into(),
            pinned: true
        }
    );
    assert_eq!(
        status(plan(
            &f,
            "PUT",
            &format!("/channels/{}/pins/{}", f.dm, f.message),
            Value::Null
        )),
        404
    );
    assert_eq!(
        status(plan(
            &f,
            "POST",
            &format!("/channels/{c}/pins/ack"),
            Value::Null
        )),
        204
    );
    assert_eq!(
        plan(&f, "POST", &format!("/channels/{c}/typing"), Value::Null),
        Plan::Typing {
            conversation: general(&f)
        }
    );
}

#[test]
fn uploads_are_planned_on_the_bridge_and_checked_against_the_limit() {
    let f = fixture();
    let c = &f.channel;
    let body = json!({"attachments": [{"id": "0", "filename": "cat.png", "file_size": 900, "content_type": "image/png"}, {"id": 1, "filename": "notes", "file_size": 3}]});
    let Plan::PrepareUploads {
        conversation,
        slots,
    } = plan(&f, "POST", &format!("/channels/{c}/attachments"), body)
    else {
        panic!("prepare");
    };
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[1].content_type, "application/octet-stream");
    assert_eq!(slots[1].client_id, "1");
    assert_ne!(slots[0].operation_id, slots[1].operation_id);
    let answer = upload_plan_response(&conversation, &slots);
    let first = &answer.body["attachments"][0];
    assert_eq!(first["upload_mode"], "singlepart");
    assert_eq!(first["upload_filename"], slots[0].operation_id.as_str());
    let url = first["upload_url"].as_str().unwrap();
    assert_eq!(
        url,
        format!(
            "/api/v1/channels/{c}/attachments/uploads/{}",
            slots[0].operation_id
        )
    );

    let mut put = request("PUT", url.strip_prefix("/api/v1").unwrap(), Value::Null);
    put.raw = vec![1, 2, 3];
    assert_eq!(
        route(&put, &f.ids, &Dir),
        Some(Plan::UploadBytes {
            operation_id: slots[0].operation_id.clone(),
            bytes: vec![1, 2, 3]
        })
    );

    let big = json!({"attachments": [{"id": "0", "filename": "big.bin", "file_size": 1_001}]});
    assert_eq!(
        status(plan(&f, "POST", &format!("/channels/{c}/attachments"), big)),
        413
    );
    let done = plan(
        &f,
        "POST",
        &format!("/channels/{c}/attachments/complete"),
        json!({"uploads": [{"upload_filename": "op", "upload_id": "x"}]}),
    );
    assert_eq!(
        done,
        Plan::Now(Response::ok(
            json!({"uploads": [{"upload_filename": "op"}]})
        ))
    );
    assert_eq!(
        plan(
            &f,
            "POST",
            &format!("/channels/{c}/attachments/abort"),
            json!({"uploads": [{"upload_filename": "op"}]})
        ),
        Plan::CancelUploads {
            operation_ids: vec!["op".into()]
        }
    );
}

#[test]
fn fluxer_only_routes_answer_404_so_the_client_degrades() {
    let f = fixture();
    let c = &f.channel;
    let m = &f.message;
    for (method, path) in [
        ("POST", format!("/channels/{c}/messages/purge")),
        ("POST", format!("/channels/{c}/messages/bulk-delete-mine")),
        ("POST", format!("/channels/{c}/messages/{m}/crosspost")),
        (
            "DELETE",
            format!("/channels/{c}/messages/{m}/attachments/5"),
        ),
        ("POST", "/channels/messages/bulk".to_owned()),
    ] {
        assert_eq!(
            status(plan(&f, method, &path, Value::Null)),
            404,
            "{method} {path}"
        );
    }
}
