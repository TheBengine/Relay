use super::*;
use crate::ids::IdMap;
use crate::messaging::message::tests::person;
use relay_protocol::{Bootstrap, MediaAsset, UserProfile};

pub(crate) struct Fixture {
    _dir: tempfile::TempDir,
    pub(crate) ids: IdMap,
    pub(crate) channel: String,
    pub(crate) dm: String,
    pub(crate) message: String,
    pub(crate) bob: String,
    pub(crate) me: String,
}

pub(crate) struct Dir;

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
    fn friends_server_id(&self) -> Option<String> {
        Some("friends".into())
    }
    fn bootstrap(&self, server_id: &str) -> Option<&Bootstrap> {
        static BOOTSTRAP: std::sync::OnceLock<Bootstrap> = std::sync::OnceLock::new();
        (server_id == "srv").then(|| {
            BOOTSTRAP.get_or_init(|| {
                let mut b: Bootstrap = serde_json::from_value(json!({
                    "server_name": "S",
                    "user": {"id": "u-me", "username": "me", "role": "member"},
                    "channels": [
                        {"id": "c-general", "name": "general", "kind": "text", "topic": ""},
                        {"id": "t1", "name": "Lunch", "kind": "text", "topic": "", "visibility": "private"},
                        {"id": "t2", "name": "Old", "kind": "text", "topic": "", "visibility": "private"},
                        {"id": "v-lounge", "name": "Lounge", "kind": "voice", "topic": ""},
                        {"id": "c-lounge-chat", "name": "Lounge chat", "kind": "text", "topic": "", "voice_parent_id": "v-lounge"},
                        {"id": "v-stage", "name": "Stage", "kind": "voice", "topic": ""}
                    ],
                    "members": [],
                    "voice_members": []
                }))
                .unwrap();
                b.assets = [("emoji", "party", "e-party"), ("sticker", "big_cat", "s-cat")]
                    .map(|(kind, name, id)| MediaAsset {
                        id: id.into(),
                        kind: kind.into(),
                        name: name.into(),
                        ..MediaAsset::default()
                    })
                    .to_vec();
                b.conversations = vec![
                    relay_protocol::ConversationInfo { channel_id: "t1".into(), kind: "thread".into(), owner_id: "u-bob".into(), parent_id: Some("c-general".into()), archived: false, member_ids: vec![] },
                    relay_protocol::ConversationInfo { channel_id: "t2".into(), kind: "thread".into(), owner_id: "u-me".into(), parent_id: Some("c-general".into()), archived: true, member_ids: vec![] },
                ];
                b
            })
        })
    }
    fn now_ms(&self) -> u64 {
        1_800_000_000_000
    }
    fn media_origin(&self) -> String {
        crate::messaging::message::tests::ORIGIN.into()
    }
}

pub(crate) fn fixture() -> Fixture {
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

pub(crate) fn request(method: &str, path: &str, body: Value) -> Request {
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

fn plan(ids: &mut IdMap, method: &str, path: &str, body: Value) -> Plan {
    route(&request(method, path, body), ids, &Dir).expect("route is ours")
}

pub(crate) fn general(f: &Fixture) -> Conversation {
    Conversation {
        server_id: "srv".into(),
        kind: ConversationKind::Channel("c-general".into()),
        fluxer_id: f.channel.clone(),
    }
}

pub(crate) fn status(plan: Plan) -> u16 {
    match plan {
        Plan::Now(response) => response.status,
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[test]
fn other_prefixes_are_not_ours() {
    let mut f = fixture();
    assert_eq!(
        route(&request("GET", "/users/@me", Value::Null), &mut f.ids, &Dir),
        None
    );
    assert_eq!(
        route(
            &request("GET", "/channels/1/webhooks", Value::Null),
            &mut f.ids,
            &Dir
        ),
        None
    );
    assert_eq!(
        route(
            &request("PATCH", &format!("/channels/{}", f.channel), Value::Null),
            &mut f.ids,
            &Dir
        ),
        None
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "GET",
            "/channels/999/messages",
            Value::Null
        )),
        404
    );
}

#[test]
fn polls_are_the_one_experiment_that_is_on() {
    let mut f = fixture();
    let plan = crate::messaging::route(&request("GET", "/experiments", Value::Null), &mut f.ids, &Dir);
    let Some(Plan::Now(response)) = plan else {
        panic!("expected an answer, got {plan:?}");
    };
    assert_eq!(response.status, 200);
    assert_eq!(
        response.body["assignments"],
        json!({"polls": {"enabled": true, "experiment_enabled": true}})
    );
}

#[test]
fn channel_and_dm_ids_become_relay_conversations() {
    let f = fixture();
    assert_eq!(conversation(&f.ids, &Dir, &f.channel), Some(general(&f)));
    assert_eq!(
        conversation(&f.ids, &Dir, &f.dm).unwrap().kind,
        ConversationKind::Direct("u-bob".into())
    );
    assert_eq!(
        conversation(&f.ids, &Dir, &f.message),
        None,
        "a message id is not a channel"
    );
}

#[test]
fn a_voice_channels_text_is_its_companion_channel() {
    let mut f = fixture();
    let voice = Ids::snowflake(&mut f.ids, Kind::Channel, "srv/v-lounge", 1_796_990_400_000);
    let found = conversation(&f.ids, &Dir, &voice).unwrap();
    assert_eq!(
        found.kind,
        ConversationKind::Channel("c-lounge-chat".into())
    );
    assert_eq!(
        found.fluxer_id, voice,
        "the page keeps its voice channel id"
    );
}

#[test]
fn a_voice_channel_without_text_shows_no_messages_and_takes_none() {
    let mut f = fixture();
    let voice = Ids::snowflake(&mut f.ids, Kind::Channel, "srv/v-stage", 1_796_990_400_000);
    let path = format!("/channels/{voice}/messages");
    let Plan::Now(response) = plan(&mut f.ids, "GET", &path, Value::Null) else {
        panic!("answered on the bridge");
    };
    assert_eq!((response.status, response.body.clone()), (200, json!([])));
    assert_eq!(
        status(plan(&mut f.ids, "POST", &path, json!({"content": "hi"}))),
        400
    );
}

#[test]
fn a_forum_posts_starter_message_is_its_oldest() {
    let mut f = fixture();
    let path = format!(
        "/channels/{}/messages?limit=50&around={}",
        f.channel, f.channel
    );
    let Plan::History { page, .. } = plan(&mut f.ids, "GET", &path, Value::Null) else {
        panic!("history");
    };
    assert_eq!(page, Page::Oldest);
}

#[test]
fn history_pages_by_relay_message_ids() {
    let mut f = fixture();
    let path = |q: &str| format!("/channels/{}/messages{q}", f.channel);
    assert_eq!(
        plan(&mut f.ids, "GET", &path("?limit=500"), Value::Null),
        Plan::History {
            conversation: general(&f),
            page: Page::Newest,
            limit: 100
        }
    );
    assert_eq!(
        plan(
            &mut f.ids,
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
            &mut f.ids,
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
            &mut f.ids,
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
        plan(&mut f.ids, "GET", &path("?before=12345"), Value::Null),
        Plan::Now(Response::ok(json!([])))
    );
}

#[test]
fn sending_turns_tokens_into_relay_text_and_keeps_the_nonce() {
    let mut f = fixture();
    let body = json!({
        "content": format!("hi <@{}> and <@{}> in <#{}>", f.bob, f.me, f.channel),
        "nonce": "n-1",
        "message_reference": {"message_id": f.message},
        "attachments": [{"id": "0", "filename": "a.png", "upload_filename": "op-1"}],
    });
    assert_eq!(
        plan(
            &mut f.ids,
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
            saved: None,
        }
    );
}

#[test]
fn a_saved_media_file_can_be_sent_alone() {
    let mut f = fixture();
    let meme = Ids::snowflake(&mut f.ids, Kind::Other, "messaging/saved-media/cat.png", 1);
    let send = |f: &mut Fixture, body: Value| {
        plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{}/messages", f.channel),
            body,
        )
    };
    let Plan::Send { content, saved, .. } =
        send(&mut f, json!({"favorite_meme_id": meme, "nonce": "n"}))
    else {
        panic!("send");
    };
    assert_eq!(content, "");
    assert_eq!(saved.as_deref(), Some("cat.png"));
    // An id that is not in the folder is refused.
    let other = Ids::snowflake(&mut f.ids, Kind::Other, "voice/session/1", 1);
    assert_eq!(
        status(send(&mut f, json!({"favorite_meme_id": other}))),
        404
    );
}

#[test]
fn sending_a_poll_writes_relays_poll_content() {
    let mut f = fixture();
    let body = json!({"poll": {"question": {"text": "Q"}, "answers": [{"poll_media": {"text": "A"}}, {"poll_media": {"text": "B"}}]}, "nonce": "n"});
    let Plan::Send {
        content, mentions, ..
    } = plan(
        &mut f.ids,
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
    let mut f = fixture();
    let path = format!("/channels/{}/messages", f.channel);
    for body in [
        json!({"content": "  "}),
        json!({"content": "hi", "tts": true}),
        json!({"content": "x".repeat(4001)}),
        json!({"content": "relay-poll:v1:{}"}),
        json!({"content": "hi", "message_reference": {"message_id": "424242"}}),
        json!({"poll": {"question": {"text": "Q"}, "answers": [{"poll_media": {"text": "A"}}]}}),
    ] {
        assert_eq!(
            status(plan(&mut f.ids, "POST", &path, body.clone())),
            400,
            "{body}"
        );
    }
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &path,
            json!({"sticker_ids": ["1"]})
        )),
        400
    );
}

#[test]
fn a_community_sticker_and_emoji_are_sent_as_relays_tokens() {
    let mut f = fixture();
    let path = format!("/channels/{}/messages", f.channel);
    let cat = f.ids.snowflake(Kind::Sticker, "srv/s-cat", 1).to_string();
    let party = f.ids.snowflake(Kind::Emoji, "srv/e-party", 1);
    let mut content = |body| match plan(&mut f.ids, "POST", &path, body) {
        Plan::Send { content, .. } => content,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        content(json!({"content": "", "sticker_ids": [cat]})),
        "<sticker:big_cat:s-cat>"
    );
    assert_eq!(
        content(json!({"content": format!("yes <:party:{party}>")})),
        "yes <emoji:party:e-party>"
    );
}

#[test]
fn a_community_emoji_reaction_is_stored_by_name() {
    let mut f = fixture();
    let party = f.ids.snowflake(Kind::Emoji, "srv/e-party", 1);
    let base = format!("/channels/{}/messages/{}/reactions", f.channel, f.message);
    let path = format!("{base}/party%3A{party}/@me");
    assert_eq!(
        plan(&mut f.ids, "PUT", &path, Value::Null),
        Plan::React {
            conversation: general(&f),
            message_id: "m1".into(),
            emoji: ":party:".into(),
            active: true
        }
    );
}

#[test]
fn edit_delete_and_get_use_relay_ids() {
    let mut f = fixture();
    let path = format!("/channels/{}/messages/{}", f.channel, f.message);
    assert_eq!(
        plan(
            &mut f.ids,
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
        plan(&mut f.ids, "DELETE", &path, Value::Null),
        Plan::Delete {
            conversation: general(&f),
            message_id: "m1".into()
        }
    );
    assert_eq!(
        plan(&mut f.ids, "GET", &path, Value::Null),
        Plan::GetMessage {
            conversation: general(&f),
            message_id: "m1".into()
        }
    );
    assert_eq!(
        status(plan(&mut f.ids, "PATCH", &path, json!({"attachments": []}))),
        404
    );
    assert_eq!(
        status(plan(&mut f.ids, "PATCH", &path, json!({"content": ""}))),
        400
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "DELETE",
            &format!("/channels/{}/messages/77", f.channel),
            Value::Null
        )),
        404
    );
}

#[test]
fn reactions_decode_the_emoji_and_refuse_poll_votes() {
    let mut f = fixture();
    let base = format!("/channels/{}/messages/{}/reactions", f.channel, f.message);
    assert_eq!(
        plan(
            &mut f.ids,
            "PUT",
            &format!("{base}/%F0%9F%91%8D/@me"),
            Value::Null
        ),
        Plan::React {
            conversation: general(&f),
            message_id: "m1".into(),
            emoji: "👍".into(),
            active: true
        }
    );
    assert_eq!(
        plan(
            &mut f.ids,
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
        plan(
            &mut f.ids,
            "GET",
            &format!("{base}/%F0%9F%91%8D"),
            Value::Null
        ),
        Plan::ReactionUsers {
            conversation: general(&f),
            message_id: "m1".into(),
            emoji: "👍".into(),
            page: UserPage::default(),
        }
    );
    // The window asks for the people at `/users`, one page at a time.
    let mut page = |query: &str| {
        let path = format!("{base}/%F0%9F%91%8D/users{query}");
        match plan(&mut f.ids, "GET", &path, Value::Null) {
            Plan::ReactionUsers { emoji, page, .. } if emoji == "👍" => page,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        page("?limit=2&after=77"),
        UserPage {
            after: Some(77),
            limit: 2
        }
    );
    assert_eq!(page("?limit=5000"), UserPage::default());
    assert_eq!(page(""), UserPage::default());
    assert_eq!(
        status(plan(
            &mut f.ids,
            "PUT",
            &format!("{base}/relay-poll-vote%3A0/@me"),
            Value::Null
        )),
        400
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "PUT",
            &format!("{base}/party%3A123/@me"),
            Value::Null
        )),
        400
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "PUT",
            &format!("{base}/%ZZ/@me"),
            Value::Null
        )),
        400
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "DELETE",
            &format!("{base}/%F0%9F%91%8D/{}", f.bob),
            Value::Null
        )),
        404
    );
    assert_eq!(status(plan(&mut f.ids, "DELETE", &base, Value::Null)), 404);
}

#[test]
fn polls_pins_and_typing() {
    let mut f = fixture();
    let c = &f.channel;
    assert_eq!(
        plan(
            &mut f.ids,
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
            &mut f.ids,
            "GET",
            &format!("/channels/{c}/polls/{}/answers/2", f.message),
            Value::Null
        ),
        Plan::PollVoters {
            conversation: general(&f),
            message_id: "m1".into(),
            answer_id: 2,
            page: UserPage::default(),
        }
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/polls/{}/expire", f.message),
            Value::Null
        )),
        404
    );
    assert_eq!(
        plan(
            &mut f.ids,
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
            &mut f.ids,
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
    let thread = format!("/channels/{}/messages/{}/thread", f.dm, f.message);
    assert!(matches!(plan(&mut f.ids,"GET",&thread,Value::Null), Plan::DirectThread { root, before: None, .. } if root == "m1"));
    for method in ["PUT", "DELETE"] {
        let path = format!("/channels/{}/pins/{}", f.dm, f.message);
        let Plan::Pin { conversation, pinned, .. } = plan(&mut f.ids, method, &path, Value::Null) else {
            panic!("expected direct pin");
        };
        assert!(matches!(conversation.kind, ConversationKind::Direct(_)));
        assert_eq!(pinned, method == "PUT");
    }
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/pins/ack"),
            Value::Null
        )),
        204
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/typing"),
            Value::Null
        ),
        Plan::Typing {
            conversation: general(&f)
        }
    );
}

#[test]
fn uploads_are_planned_on_the_bridge_and_checked_against_the_limit() {
    let mut f = fixture();
    let c = &f.channel;
    let body = json!({"attachments": [{"id": "0", "filename": "cat.png", "file_size": 900, "content_type": "image/png"}, {"id": 1, "filename": "notes", "file_size": 3}]});
    let Plan::PrepareUploads {
        conversation,
        slots,
    } = plan(
        &mut f.ids,
        "POST",
        &format!("/channels/{c}/attachments"),
        body,
    )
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
            "/channels/{c}/attachments/uploads/{}",
            slots[0].operation_id
        )
    );

    let mut put = request("PUT", url, Value::Null);
    put.raw = vec![1, 2, 3];
    assert_eq!(
        route(&put, &mut f.ids, &Dir),
        Some(Plan::UploadBytes {
            operation_id: slots[0].operation_id.clone(),
            bytes: vec![1, 2, 3]
        })
    );

    let big = json!({"attachments": [{"id": "0", "filename": "big.bin", "file_size": 1_001}]});
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/attachments"),
            big
        )),
        413
    );
    let done = plan(
        &mut f.ids,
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
            &mut f.ids,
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
    let mut f = fixture();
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
    ] {
        assert_eq!(
            status(plan(&mut f.ids, method, &path, Value::Null)),
            404,
            "{method} {path}"
        );
    }
}

fn thread_id(f: &mut Fixture, id: &str) -> String {
    Ids::snowflake(
        &mut f.ids,
        Kind::Channel,
        &format!("srv/{id}"),
        1_796_990_400_000,
    )
}

fn thread_conv(fluxer: &str, id: &str) -> Conversation {
    Conversation {
        server_id: "srv".into(),
        kind: ConversationKind::Channel(id.into()),
        fluxer_id: fluxer.into(),
    }
}

#[test]
fn new_threads_and_forum_posts_become_relay_conversations() {
    let mut f = fixture();
    let c = f.channel.clone();
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/threads"),
            json!({"name": " Lunch ", "type": 11})
        ),
        Plan::CreateThread {
            parent: general(&f),
            name: "Lunch".into(),
            from_message: None,
            first: None
        }
    );
    let from = plan(
        &mut f.ids,
        "POST",
        &format!("/channels/{c}/messages/{}/threads", f.message),
        json!({"name": "Re: that"}),
    );
    assert_eq!(
        from,
        Plan::CreateThread {
            parent: general(&f),
            name: "Re: that".into(),
            from_message: Some("m1".into()),
            first: None
        }
    );
    let post =
        json!({"name": "Desk", "message": {"content": format!("look <@{}>", f.bob), "nonce": "n"}});
    let Plan::CreateThread {
        first: Some(first), ..
    } = plan(&mut f.ids, "POST", &format!("/channels/{c}/threads"), post)
    else {
        panic!("post");
    };
    assert_eq!(first.content, "look @bob");
    assert_eq!(first.mentions, ["u-bob"]);
    assert_eq!(first.nonce, "n");
    for body in [json!({"name": ""}), json!({"name": "x".repeat(65)})] {
        assert_eq!(
            status(plan(
                &mut f.ids,
                "POST",
                &format!("/channels/{c}/threads"),
                body
            )),
            400
        );
    }
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/threads"),
            json!({"name": "p", "type": 12})
        )),
        404
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/threads"),
            json!({"name": "p", "applied_tags": ["1"]})
        )),
        404
    );
}

#[test]
fn forum_post_with_files_is_read_from_the_form() {
    let mut f = fixture();
    let c = f.channel.clone();
    let mut raw = Vec::new();
    raw.extend_from_slice(
        b"--XyZ\r\nContent-Disposition: form-data; name=\"payload_json\"\r\n\r\n",
    );
    raw.extend_from_slice(br#"{"name":"Desk","message":{"content":"mine"}}"#);
    raw.extend_from_slice(b"\r\n--XyZ\r\nContent-Disposition: form-data; name=\"files[0]\"; filename=\"desk.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n");
    raw.extend_from_slice(&[1, 2, 3]);
    raw.extend_from_slice(b"\r\n--XyZ--\r\n");
    let mut request = request("POST", &format!("/channels/{c}/threads"), Value::Null);
    request.raw = raw;
    let Some(Plan::CreateThread {
        name,
        first: Some(first),
        ..
    }) = route(&request, &mut f.ids, &Dir)
    else {
        panic!("multipart post");
    };
    assert_eq!(name, "Desk");
    assert_eq!(first.content, "mine");
    assert_eq!(first.files[0].filename, "desk.jpg");
    assert_eq!(first.files[0].bytes, [1, 2, 3]);
}

#[test]
fn thread_settings_lists_and_follows() {
    let mut f = fixture();
    let t1 = thread_id(&mut f, "t1");
    let c = f.channel.clone();
    let Plan::Now(found) = plan(&mut f.ids, "GET", &format!("/channels/{t1}"), Value::Null) else {
        panic!("get")
    };
    assert_eq!(found.body["name"], "Lunch");
    assert_eq!(
        plan(
            &mut f.ids,
            "PATCH",
            &format!("/channels/{t1}"),
            json!({"archived": true, "name": "Lunch 2"})
        ),
        Plan::UpdateThread {
            thread: thread_conv(&t1, "t1"),
            name: Some("Lunch 2".into()),
            archived: Some(true)
        }
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "PATCH",
            &format!("/channels/{t1}"),
            json!({"locked": true})
        )),
        404
    );
    assert_eq!(
        route(
            &request("PATCH", &format!("/channels/{c}"), json!({"name": "x"})),
            &mut f.ids,
            &Dir
        ),
        None,
        "channel settings are not ours"
    );
    let Plan::Now(archived) = plan(
        &mut f.ids,
        "GET",
        &format!("/channels/{c}/threads/archived/public"),
        Value::Null,
    ) else {
        panic!("archived")
    };
    assert_eq!(archived.body["threads"][0]["name"], "Old");
    let Plan::Now(search) = plan(
        &mut f.ids,
        "GET",
        &format!("/channels/{c}/threads/search?name=lun&archived=false"),
        Value::Null,
    ) else {
        panic!("search")
    };
    assert_eq!(search.body["total_results"], 1);
    assert_eq!(
        plan(
            &mut f.ids,
            "PUT",
            &format!("/channels/{t1}/thread-members/@me"),
            Value::Null
        ),
        Plan::FollowThread {
            thread: thread_conv(&t1, "t1"),
            follow: true
        }
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "PATCH",
            &format!("/channels/{t1}/thread-members/@me/settings"),
            json!({"muted": true})
        ),
        Plan::ThreadSettings {
            thread: thread_conv(&t1, "t1"),
            body: json!({"muted": true})
        }
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "DELETE",
            &format!("/channels/{t1}/thread-members/{}", f.bob),
            Value::Null
        )),
        404
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/tags"),
            json!({"name": "x"})
        )),
        404
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/post-data"),
            json!({"thread_ids": [t1, "999"]})
        ),
        Plan::PostData {
            forum: general(&f),
            threads: vec![thread_conv(&t1, "t1")]
        }
    );
    let dm = f.dm.clone();
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{dm}/threads"),
            json!({"name": "x"})
        )),
        404
    );
}

#[test]
fn a_forward_names_the_original_and_what_of_it_is_sent() {
    let mut f = fixture();
    let file = Ids::snowflake(&mut f.ids, Kind::Attachment, "srv/a1", 1);
    let path = format!("/channels/{}/messages", f.dm);
    let forward = |f: &mut Fixture, extra: Value| {
        let mut reference = json!({"message_id": f.message, "channel_id": f.channel, "type": 1});
        for (key, value) in extra.as_object().unwrap() {
            reference[key] = value.clone();
        }
        let body = json!({"content": "", "nonce": "n", "message_reference": reference});
        plan(&mut f.ids, "POST", &path, body)
    };
    let Plan::Forward { conversation, source, message_id, part, nonce } = forward(&mut f, json!({}))
    else {
        panic!("forward");
    };
    assert_eq!(conversation.fluxer_id, f.dm);
    assert_eq!(source, general(&f));
    assert_eq!((message_id.as_str(), nonce.as_str()), ("m1", "n"));
    assert_eq!(part, ForwardPart::Whole);
    let one = forward(&mut f, json!({"attachment_ids": [file]}));
    assert!(matches!(one, Plan::Forward { part: ForwardPart::Files(ids), .. } if ids == ["a1"]));
    let link = forward(&mut f, json!({"embed_indices": [0]}));
    assert!(matches!(link, Plan::Forward { part: ForwardPart::Link, .. }));
    assert_eq!(status(forward(&mut f, json!({"message_id": "424242"}))), 404);
}
