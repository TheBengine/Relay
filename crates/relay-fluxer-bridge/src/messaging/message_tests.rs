use super::*;
use crate::ids::IdMap;
use relay_protocol::UserProfile;

pub(crate) struct Community {
    pub members: Vec<User>,
    pub channels: Vec<(String, String)>,
}

impl Lookup for Community {
    fn member(&self, user_id: &str) -> Option<User> {
        self.members.iter().find(|m| m.id == user_id).cloned()
    }
    fn channel_by_name(&self, name: &str) -> Option<String> {
        self.channels
            .iter()
            .find(|(_, n)| n == name)
            .map(|(id, _)| id.clone())
    }
    fn is_group(&self, channel_id: &str) -> bool {
        channel_id == "g-friends"
    }
    fn voice_parent(&self, channel_id: &str) -> Option<String> {
        (channel_id == "c-lounge-chat").then(|| "v-lounge".to_owned())
    }
    fn image_size(&self, attachment_id: &str) -> Option<(u32, u32)> {
        (attachment_id == "a-sized").then_some((640, 480))
    }
    fn link_preview(
        &self,
        content: &str,
    ) -> Option<(String, relay_protocol::chat_features::LinkPreview, bool)> {
        content.contains("https://example.org/a").then(|| {
            (
                "https://example.org/a".to_owned(),
                relay_protocol::chat_features::LinkPreview {
                    url: "https://example.org/a".into(),
                    site_name: "Example".into(),
                    title: "A page".into(),
                    description: String::new(),
                    image_url: Some("/api/link-preview/image/x".into()),
                    image_width: Some(400),
                    image_height: Some(200),
                },
                true,
            )
        })
    }
    fn media_origin(&self) -> &str {
        ORIGIN
    }
}

pub(crate) const ORIGIN: &str = "http://127.0.0.1:47800";

pub(crate) fn person(id: &str, name: &str) -> User {
    User {
        id: id.into(),
        username: name.into(),
        role: "member".into(),
        profile: UserProfile::default(),
    }
}

pub(crate) fn community() -> Community {
    Community {
        members: vec![person("u-me", "me"), person("u-bob", "bob")],
        channels: vec![("c-general".into(), "general".into())],
    }
}

pub(crate) const SCOPE: Scope<'static> = Scope {
    server_id: "srv",
    own_user_id: "u-me",
    now_ms: 1_800_000_000_000,
};

pub(crate) fn text(id: &str, author: &User, content: &str, at: &str) -> Message {
    Message {
        id: id.into(),
        channel_id: Some("c-general".into()),
        author: author.clone(),
        content: content.into(),
        created_at: at.into(),
        ..Message::default()
    }
}

fn map() -> (tempfile::TempDir, IdMap) {
    let dir = tempfile::tempdir().unwrap();
    let map = IdMap::open(dir.path()).unwrap();
    (dir, map)
}

#[test]
fn plain_message_has_every_required_field() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let message = text("m1", &bob, "hello", "2026-12-11T12:00:00.250+00:00");
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    for field in [
        "id",
        "channel_id",
        "author",
        "type",
        "flags",
        "content",
        "timestamp",
        "pinned",
        "mention_everyone",
        "tts",
        "mentions",
        "mention_roles",
    ] {
        assert!(value.get(field).is_some(), "{field}");
    }
    assert_eq!(value["content"], "hello");
    assert_eq!(value["timestamp"], "2026-12-11T12:00:00.250Z");
    assert_eq!(value["edited_timestamp"], Value::Null);
    assert_eq!(value["type"], TYPE_DEFAULT);
    assert_eq!(value["author"]["username"], "bob");
    assert_eq!(value["channel_id"], SCOPE.channel_id(&mut ids, "c-general"));
    assert!(value.get("relay").is_none());
    assert!(value.get("poll").is_none());
    let flake: u64 = value["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(
        (flake >> crate::ids::TIMESTAMP_SHIFT) + crate::ids::EPOCH_MS,
        1_796_990_400_250
    );
}

#[test]
fn a_voice_companions_messages_show_in_the_voice_channel() {
    let (_dir, mut ids) = map();
    let mut message = text("m1", &person("u-bob", "bob"), "hi", "2026-12-11T12:00:00Z");
    message.channel_id = Some("c-lounge-chat".into());
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    assert_eq!(value["channel_id"], SCOPE.channel_id(&mut ids, "v-lounge"));
}

#[test]
fn same_message_keeps_its_id_and_order_follows_time() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let first = text("m1", &bob, "a", "2026-12-11T12:00:00Z");
    let second = text("m2", &bob, "b", "2026-12-11T12:00:00Z");
    let a = snowflake(&SCOPE, &mut ids, &first).parse::<u64>().unwrap();
    let b = snowflake(&SCOPE, &mut ids, &second).parse::<u64>().unwrap();
    assert!(a < b);
    assert_eq!(
        snowflake(&SCOPE, &mut ids, &first).parse::<u64>().unwrap(),
        a
    );
}

#[test]
fn mentions_become_fluxer_tokens_and_users() {
    let (_dir, mut ids) = map();
    let me = person("u-me", "me");
    let mut message = text("m1", &me, "hi @bob in #general", "2026-12-11T12:00:00Z");
    message.mentions = vec!["u-bob".into()];
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    let bob = SCOPE.user_id(&mut ids, "u-bob");
    let general = SCOPE.channel_id(&mut ids, "c-general");
    assert_eq!(value["content"], format!("hi <@{bob}> in <#{general}>"));
    assert_eq!(value["mentions"][0]["id"], bob);
}

#[test]
fn replies_link_to_a_loaded_or_already_shown_target() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let target = text("m1", &bob, "question", "2026-12-11T12:00:00Z");
    let mut answer = text("m2", &bob, "answer", "2026-12-11T12:01:00Z");
    answer.reply_to_id = Some("m1".into());

    let unseen = to_fluxer(&SCOPE, &mut ids, &community(), &answer, None, None).unwrap();
    assert_eq!(
        unseen["type"], TYPE_DEFAULT,
        "unknown target: no link, no guessed id"
    );
    assert!(unseen.get("message_reference").is_none());
    assert!(
        Ids::existing(&ids, Kind::Message, "srv/m1").is_none(),
        "no id was made up for the target"
    );

    let loaded = to_fluxer(&SCOPE, &mut ids, &community(), &answer, Some(&target), None).unwrap();
    let target_id = snowflake(&SCOPE, &mut ids, &target);
    assert_eq!(loaded["type"], TYPE_REPLY);
    assert_eq!(loaded["message_reference"]["message_id"], target_id);
    assert_eq!(loaded["referenced_message"]["content"], "question");

    let shown_before = to_fluxer(&SCOPE, &mut ids, &community(), &answer, None, None).unwrap();
    assert_eq!(shown_before["message_reference"]["message_id"], target_id);
    assert_eq!(shown_before["referenced_message"], Value::Null);
}

#[test]
fn polls_hide_their_content_and_votes() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let poll = RelayPoll {
        question: "Q".into(),
        options: vec!["A".into(), "B".into()],
        multiple: false,
    };
    let mut message = text("m1", &bob, &poll.content(), "2026-12-11T12:00:00Z");
    message.reactions = vec![
        Reaction {
            emoji: "relay-poll-vote:1".into(),
            user_ids: vec!["u-me".into()],
        },
        Reaction {
            emoji: "👍".into(),
            user_ids: vec!["u-bob".into(), "u-me".into()],
        },
    ];
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    assert_eq!(value["content"], "");
    assert_eq!(
        value["poll"]["results"]["answer_counts"],
        json!([{"id": 2, "count": 1, "me_voted": true}])
    );
    assert_eq!(
        value["reactions"],
        json!([{"emoji": {"id": null, "name": "👍"}, "count": 2, "me": true}])
    );
}

#[test]
fn the_people_behind_a_reaction_and_a_vote_come_in_pages() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let poll = RelayPoll {
        question: "Q".into(),
        options: vec!["A".into(), "B".into()],
        multiple: false,
    };
    let mut message = text("m1", &bob, &poll.content(), "2026-12-11T12:00:00Z");
    message.reactions = vec![
        Reaction {
            emoji: "relay-poll-vote:1".into(),
            user_ids: vec!["u-bob".into()],
        },
        Reaction {
            emoji: "👍".into(),
            user_ids: vec!["u-gone".into(), "u-bob".into()],
        },
    ];
    let lookup = Community {
        members: vec![bob],
        channels: vec![],
    };
    let mut names = Vec::new();
    let mut page = UserPage {
        after: None,
        limit: 1,
    };
    for more in [true, false] {
        let got = reaction_users(&SCOPE, &mut ids, &lookup, &message, "👍", &page);
        assert_eq!(got["has_more"], more);
        assert_eq!(got["next_after"].is_string(), more);
        let users = got["items"].as_array().unwrap();
        assert_eq!(users.len(), 1);
        names.push(users[0]["username"].as_str().unwrap().to_owned());
        page.after = got["next_after"].as_str().and_then(|id| id.parse().ok());
    }
    names.sort();
    assert_eq!(names, ["Former member", "bob"]);

    let all = UserPage::default();
    let mut voters = |answer| poll_voters(&SCOPE, &mut ids, &lookup, &message, answer, &all);
    assert_eq!(voters(1).unwrap()["users"], json!([]));
    assert_eq!(voters(2).unwrap()["users"][0]["username"], "bob");
    assert_eq!(voters(3), None);
    assert_eq!(voters(0), None);
}

#[test]
fn voice_messages_get_the_flag_and_an_ogg_url() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let mut message = text("m1", &bob, "", "2026-12-11T12:00:00Z");
    message.attachments = vec![
        Attachment {
            id: "a1".into(),
            name: "Voice message.rvc".into(),
            mime: "audio/x-relay-voice".into(),
            size: 900,
            url: "/api/uploads/a1".into(),
        },
        Attachment {
            id: "a2".into(),
            name: "cat.png".into(),
            mime: "image/png".into(),
            size: 5,
            url: "/api/uploads/a2".into(),
        },
    ];
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    assert_eq!(value["flags"], voice::VOICE_MESSAGE_FLAG);
    let voice = &value["attachments"][0];
    assert_eq!(voice["content_type"], media::OGG_OPUS);
    let id = voice["id"].as_str().unwrap();
    assert_eq!(voice["url"], media::attachment_url(ORIGIN, id));
    assert!(voice["url"]
        .as_str()
        .unwrap()
        .starts_with("http://127.0.0.1:47800/media/"));
    assert_eq!(value["attachments"][1]["content_type"], "image/png");
    assert!(
        !value.to_string().contains("/api/uploads"),
        "Relay's server URLs never reach the page"
    );
}

#[test]
fn unreadable_messages_stay_in_place_with_a_marker() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let message = text("m1", &bob, "ciphertext-ish", "2026-12-11T12:00:00Z");
    let protection = Protection::Unavailable("This device was added later".into());
    let value = to_fluxer(
        &SCOPE,
        &mut ids,
        &community(),
        &message,
        None,
        Some(&protection),
    )
    .unwrap();
    assert_eq!(value["content"], "");
    assert_eq!(
        value["relay"],
        json!({"protection": "unavailable", "reason": "This device was added later"})
    );
    let legacy = to_fluxer(
        &SCOPE,
        &mut ids,
        &community(),
        &message,
        None,
        Some(&Protection::Legacy),
    )
    .unwrap();
    assert_eq!(legacy["content"], "ciphertext-ish");
    assert_eq!(legacy["relay"]["protection"], "legacy");
}

#[test]
fn direct_messages_use_the_conversation_with_the_other_person() {
    let (_dir, mut ids) = map();
    let me = person("u-me", "me");
    let bob = person("u-bob", "bob");
    let mut mine = text("m1", &me, "hi", "2026-12-11T12:00:00Z");
    mine.channel_id = None;
    mine.recipient_id = Some("u-bob".into());
    let mut theirs = text("m2", &bob, "hey", "2026-12-11T12:00:01Z");
    theirs.channel_id = None;
    theirs.recipient_id = Some("u-me".into());
    let a = to_fluxer(&SCOPE, &mut ids, &community(), &mine, None, None).unwrap();
    let b = to_fluxer(&SCOPE, &mut ids, &community(), &theirs, None, None).unwrap();
    assert_eq!(a["channel_id"], b["channel_id"]);
    assert_eq!(
        Ids::existing(&ids, Kind::DmChannel, "srv/u-bob").as_deref(),
        a["channel_id"].as_str()
    );
}

#[test]
fn group_messages_use_the_group_conversation_id() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let mut message = text("m1", &bob, "hi all", "2026-12-11T12:00:00Z");
    message.channel_id = Some("g-friends".into());
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    assert_eq!(
        Ids::existing(&ids, Kind::GroupDm, "g-friends").as_deref(),
        value["channel_id"].as_str()
    );
}

#[test]
fn a_picture_gets_its_size_once_known_so_it_shows_inline() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let mut message = text("m1", &bob, "", "2026-12-11T12:00:00Z");
    let picture = |id: &str| Attachment {
        id: id.into(),
        name: "cat.png".into(),
        mime: "image/png".into(),
        size: 5,
        url: format!("/api/uploads/{id}"),
    };
    message.attachments = vec![picture("a-sized"), picture("a-new")];
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    assert_eq!(value["attachments"][0]["width"], 640);
    assert_eq!(value["attachments"][0]["height"], 480);
    assert!(value["attachments"][1].get("width").is_none());
    assert!(wants_size(&picture("x")));
    let mut voice = picture("v");
    voice.name = "Voice message.rvc".into();
    voice.mime = "audio/x-relay-voice".into();
    assert!(!wants_size(&voice));
}

#[test]
fn a_links_preview_becomes_a_link_embed_with_the_picture_on_the_bridge() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let message = text(
        "m1",
        &bob,
        "see https://example.org/a",
        "2026-12-11T12:00:00Z",
    );
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &message, None, None).unwrap();
    let embed = &value["embeds"][0];
    assert_eq!(embed["type"], "link");
    assert_eq!(embed["title"], "A page");
    assert_eq!(embed["provider"]["name"], "Example");
    assert!(embed["thumbnail"]["proxy_url"]
        .as_str()
        .unwrap()
        .starts_with("http://127.0.0.1:47800/media/previews/"));
    let plain = text("m2", &bob, "no link here", "2026-12-11T12:00:00Z");
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &plain, None, None).unwrap();
    assert_eq!(value["embeds"], json!([]));
}

#[test]
fn mentions_match_usernames_case_insensitively() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let mut c = community();
    c.members.push(person("u-ninja", "Ninja"));
    let mut message = text("m1", &bob, "hey @ninja and @NINJA", "2026-12-11T12:00:00Z");
    message.mentions = vec!["u-ninja".into()];
    let value = to_fluxer(&SCOPE, &mut ids, &c, &message, None, None).unwrap();
    let ninja_flake = value["mentions"][0]["id"].as_str().unwrap();
    assert_eq!(
        value["content"],
        format!("hey <@{ninja_flake}> and <@{ninja_flake}>")
    );
}

#[test]
fn a_forwarded_message_shows_its_words_and_link_as_a_copy_inside_it() {
    let (_dir, mut ids) = map();
    let bob = person("u-bob", "bob");
    let content = forwards::wrap("see https://example.org/a");
    let sent = text("m1", &bob, &content, "2026-12-11T12:00:00Z");
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &sent, None, None).unwrap();
    assert_eq!(value["content"], "");
    assert_eq!(value["embeds"], json!([]));
    let snapshot = &value["message_snapshots"][0];
    assert_eq!(snapshot["content"], "see https://example.org/a");
    assert_eq!(snapshot["embeds"].as_array().unwrap().len(), 1);

    let plain = text("m2", &bob, "hello", "2026-12-11T12:00:00Z");
    let value = to_fluxer(&SCOPE, &mut ids, &community(), &plain, None, None).unwrap();
    assert!(value.get("message_snapshots").is_none());
}
