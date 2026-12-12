use super::*;
use crate::ids::IdMap;
use crate::messaging::message::tests::ORIGIN;
use crate::messaging::routes::tests::{fixture, general, request, status, Dir, Fixture};
use crate::messaging::routes::ConversationKind;

fn plan(ids: &mut IdMap, method: &str, path: &str, body: Value) -> Plan {
    crate::messaging::route(&request(method, path, body), ids, &Dir).expect("route is ours")
}

fn dm(f: &Fixture) -> Conversation {
    Conversation {
        server_id: "srv".into(),
        kind: ConversationKind::Direct("u-bob".into()),
        fluxer_id: f.dm.clone(),
    }
}

fn guild(f: &mut Fixture) -> String {
    Ids::snowflake(&mut f.ids, Kind::Community, "srv", 1_796_990_400_000)
}

fn body(plan: Plan) -> Value {
    match plan {
        Plan::Now(response) => {
            assert_eq!(response.status, 200);
            response.body
        }
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[test]
fn routes_of_other_areas_are_left_alone() {
    let mut f = fixture();
    let call = format!("/channels/{}/call", f.channel);
    let ring = format!("/channels/{}/call/ring", f.dm);
    for (method, path) in [
        ("GET", call.as_str()),
        ("POST", ring.as_str()),
        ("GET", "/rtc-regions"),
        ("GET", "/streams/1/preview"),
        ("GET", "/users/@me/settings"),
        ("GET", "/users/@me/relationships"),
        ("GET", "/gifs/categories"),
        ("POST", "/read-states/other"),
        ("GET", "/search/guilds"),
    ] {
        assert_eq!(
            crate::messaging::route(&request(method, path, Value::Null), &mut f.ids, &Dir),
            None,
            "{method} {path}"
        );
    }
}

#[test]
fn snowflake_times_come_back() {
    let mut f = fixture();
    let at = 1_797_000_000_123;
    let id = Ids::snowflake(&mut f.ids, Kind::Message, "srv/m-time", at);
    assert_eq!(snowflake_ms(&id), Some(at));
    assert_eq!(snowflake_ms("x"), None);
}

#[test]
fn bulk_previews_resolve_channels_and_anchors() {
    let mut f = fixture();
    let (c, d, m) = (f.channel.clone(), f.dm.clone(), f.message.clone());
    let got = plan(
        &mut f.ids,
        "POST",
        "/channels/messages/bulk",
        json!({"requests": [
            {"channel_id": c, "limit": 5},
            {"channel_id": d, "limit": 500, "around": m},
            {"channel_id": "999", "limit": 5},
            {"channel_id": c, "limit": 5, "after": "12345"},
        ]}),
    );
    assert_eq!(
        got,
        Plan::Previews {
            wants: vec![
                Preview {
                    conversation: general(&f),
                    page: Page::Newest,
                    limit: 5
                },
                Preview {
                    conversation: dm(&f),
                    page: Page::Around("m1".into()),
                    limit: 50
                },
            ],
            shape: PreviewShape::Bulk,
        }
    );
    assert_eq!(
        body(plan(
            &mut f.ids,
            "POST",
            "/channels/messages/bulk",
            json!({"requests": []})
        )),
        json!({"channels": []})
    );
}

#[test]
fn preload_asks_for_the_newest_message_and_answers_a_map() {
    let mut f = fixture();
    let d = f.dm.clone();
    let got = plan(
        &mut f.ids,
        "POST",
        "/users/@me/preload-messages",
        json!({"channels": [d, "404"]}),
    );
    assert_eq!(
        got,
        Plan::Previews {
            wants: vec![Preview {
                conversation: dm(&f),
                page: Page::Newest,
                limit: 1
            }],
            shape: PreviewShape::Preload,
        }
    );
    let found = vec![
        (dm(&f), vec![json!({"id": "2"}), json!({"id": "1"})]),
        (general(&f), vec![]),
    ];
    assert_eq!(
        previews_response(PreviewShape::Preload, found.clone()).body,
        json!({ d.clone(): {"id": "2"} })
    );
    assert_eq!(
        previews_response(PreviewShape::Bulk, found).body["channels"][0],
        json!({"channel_id": d, "messages": [{"id": "2"}, {"id": "1"}]})
    );
}

#[test]
fn search_reads_fluxers_filters_into_relays() {
    let mut f = fixture();
    let g = guild(&mut f);
    let since = Ids::snowflake(&mut f.ids, Kind::Message, "srv/m-old", 1_797_000_000_000);
    let bob = f.bob.clone();
    let got = plan(
        &mut f.ids,
        "POST",
        "/search/messages",
        json!({
            "content": "  Hello World ",
            "has": ["image"],
            "author_id": [bob],
            "min_id": since,
            "context_guild_id": g,
            "scope": "current",
            "hits_per_page": 10,
            "page": 2,
        }),
    );
    let Plan::Search(query) = got else {
        panic!("{got:?}")
    };
    assert_eq!(
        *query,
        SearchQuery {
            text: "hello world".into(),
            area: SearchArea::Servers {
                server_ids: vec!["srv".into()],
                channels: true,
                directs: false
            },
            author: Some(Author::Member {
                server_id: "srv".into(),
                user_id: "u-bob".into()
            }),
            content: Content::Image,
            since_ms: Some(1_797_000_000_000),
            until_ms: None,
            page: 2,
            per_page: 10,
            oldest_first: false,
        }
    );
    assert_eq!(query.hits_needed(), 20);
    let mut page_one = query.clone();
    page_one.page = 1;
    assert_eq!(page_one.cache_key(), query.cache_key());
}

#[test]
fn search_areas_follow_scope_and_channels() {
    let mut f = fixture();
    let (c, d, me) = (f.channel.clone(), f.dm.clone(), f.me.clone());
    let area =
        |f: &mut Fixture, body: Value| match plan(&mut f.ids, "POST", "/search/messages", body) {
            Plan::Search(query) => query.area,
            other => panic!("{other:?}"),
        };
    assert_eq!(
        area(&mut f, json!({"channel_id": [c, "77"], "channel_ids": [c]})),
        SearchArea::Conversations(vec![general(&f)])
    );
    assert_eq!(
        area(&mut f, json!({"context_channel_id": d})),
        SearchArea::Conversations(vec![dm(&f)])
    );
    assert_eq!(
        area(&mut f, json!({"scope": "all_dms"})),
        SearchArea::Everywhere {
            channels: false,
            directs: true
        }
    );
    assert_eq!(
        area(&mut f, json!({"scope": "all"})),
        SearchArea::Everywhere {
            channels: true,
            directs: true
        }
    );
    let Plan::Search(query) = plan(
        &mut f.ids,
        "POST",
        "/search/messages",
        json!({"author_id": [me], "sort_order": "asc", "contents": ["one"]}),
    ) else {
        panic!()
    };
    assert_eq!(query.author, Some(Author::Own));
    assert!(query.oldest_first);
    assert_eq!(query.text, "one");
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            "/search/messages",
            json!({"channel_id": ["77"]})
        )),
        404
    );
}

#[test]
fn search_refuses_filters_relay_cannot_apply() {
    let mut f = fixture();
    for refused in [
        json!({"pinned": true}),
        json!({"has": ["image", "video"]}),
        json!({"has": ["poll"]}),
        json!({"author_id": ["1", "2"]}),
        json!({"exclude_author_id": ["1"]}),
        json!({"contents": ["a", "b"]}),
    ] {
        assert_eq!(
            status(plan(
                &mut f.ids,
                "POST",
                "/search/messages",
                refused.clone()
            )),
            400,
            "{refused}"
        );
    }
    // Filters sent empty are fine.
    assert!(matches!(
        plan(
            &mut f.ids,
            "POST",
            "/search/messages",
            json!({"pinned": false, "mentions": [], "content": "x"})
        ),
        Plan::Search(_)
    ));
    // An author this PC never saw cannot have written anything.
    let empty = body(plan(
        &mut f.ids,
        "POST",
        "/search/messages",
        json!({"author_id": ["424242"]}),
    ));
    assert_eq!(empty["total"], 0);
    assert_eq!(empty["messages"], json!([]));
}

#[test]
fn mention_inbox_pages_by_time_and_forgets_locally() {
    let mut f = fixture();
    let g = guild(&mut f);
    let m = f.message.clone();
    let got = plan(
        &mut f.ids,
        "GET",
        &format!("/users/@me/mentions?limit=500&before={m}&guild_id={g}"),
        Value::Null,
    );
    assert_eq!(
        got,
        Plan::Mentions {
            server_id: Some("srv".into()),
            before_ms: snowflake_ms(&m),
            limit: 100
        }
    );
    assert_eq!(
        plan(&mut f.ids, "GET", "/users/@me/mentions", Value::Null),
        Plan::Mentions {
            server_id: None,
            before_ms: None,
            limit: 25
        }
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "DELETE",
            &format!("/users/@me/mentions/{m}"),
            Value::Null
        ),
        Plan::ForgetMentions {
            keys: vec!["srv/m1".into()],
            dismiss: true
        }
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            "/users/@me/mentions/read",
            json!({"message_ids": [m, "5"]})
        ),
        Plan::ForgetMentions {
            keys: vec!["srv/m1".into()],
            dismiss: false
        }
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "DELETE",
            "/users/@me/mentions/5",
            Value::Null
        )),
        204
    );
    assert_eq!(mention_deleted(&m).data, json!({"message_id": m}));
}

#[test]
fn read_marks_become_relay_marks() {
    let mut f = fixture();
    let (c, d, m) = (f.channel.clone(), f.dm.clone(), f.message.clone());
    let got = plan(
        &mut f.ids,
        "POST",
        "/read-states/ack",
        json!({"read_states": [
            {"channel_id": c, "message_id": m, "mention_count": 0, "manual": false},
            {"channel_id": d, "message_id": m},
            {"channel_id": c, "message_id": "1"},
            {"channel_id": "1", "message_id": m},
        ]}),
    );
    let Plan::Ack { entries } = got else {
        panic!("not an ack: {got:?}");
    };
    let marks: Vec<(Conversation, &str)> = entries
        .iter()
        .map(|entry| (entry.conversation.clone(), entry.message_id.as_str()))
        .collect();
    assert_eq!(marks, vec![(general(&f), "m1"), (dm(&f), "m1")]);
    // The client reads the marks back from the answer.
    let answer = ack_response(&entries);
    assert_eq!(answer.status, 200);
    assert_eq!(answer.body["read_states"][0]["id"], json!(c));
    assert_eq!(answer.body["read_states"][0]["last_message_id"], json!(m));
    assert_eq!(answer.body["read_states"][1]["id"], json!(d));
    let Plan::Now(empty) = plan(
        &mut f.ids,
        "POST",
        "/read-states/ack",
        json!({"read_states": []}),
    ) else {
        panic!("an empty ack is answered at once");
    };
    assert_eq!(empty.body, json!({"read_states": []}));
}

#[test]
fn saved_messages_are_local_references() {
    let mut f = fixture();
    let (c, m) = (f.channel.clone(), f.message.clone());
    assert_eq!(
        plan(
            &mut f.ids,
            "GET",
            &format!("/users/@me/saved-messages?limit=10&before={m}"),
            Value::Null
        ),
        Plan::SavedMessages {
            before: Some("srv/m1".into()),
            limit: 10
        }
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            "/users/@me/saved-messages",
            json!({"channel_id": c, "message_id": m})
        ),
        Plan::SaveMessage {
            conversation: general(&f),
            message_id: "m1".into()
        }
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            "/users/@me/saved-messages",
            json!({"channel_id": c, "message_id": "3"})
        )),
        404
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "DELETE",
            &format!("/users/@me/saved-messages/{m}"),
            Value::Null
        ),
        Plan::UnsaveMessage {
            key: "srv/m1".into()
        }
    );
    let entry = saved_entry(&m, &c, None);
    assert_eq!(entry["status"], "missing_permissions");
    assert_eq!(entry["message"], Value::Null);
    let entry = saved_entry(&m, &c, Some(json!({"id": m})));
    assert_eq!(entry["status"], "available");
    assert_eq!(entry["id"], m);
}

#[test]
fn saved_media_is_the_local_folder() {
    let mut f = fixture();
    let (c, m) = (f.channel.clone(), f.message.clone());
    let attachment = Ids::snowflake(&mut f.ids, Kind::Attachment, "srv/a1", 1);
    assert_eq!(
        plan(&mut f.ids, "GET", "/users/@me/memes", Value::Null),
        Plan::Memes
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/messages/{m}/memes"),
            json!({"attachment_id": attachment, "name": "  cat  "})
        ),
        Plan::SaveMeme {
            source: MemeSource::Attachment {
                conversation: general(&f),
                message_id: "m1".into(),
                attachment_id: Some("a1".into())
            },
            name: Some("cat".into())
        }
    );
    // A message's embed: its GIF or its link preview's picture.
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            &format!("/channels/{c}/messages/{m}/memes"),
            json!({"embed_index": 0})
        ),
        Plan::SaveMeme {
            source: MemeSource::Embed {
                conversation: general(&f),
                message_id: "m1".into(),
                index: 0
            },
            name: None
        }
    );
    assert_eq!(
        saved_preview_name("https://user@www.Example.com:8443/a?b", "0123456789abcdef"),
        "Example.com-012345.png"
    );
    assert_eq!(
        saved_preview_name("nonsense", "abcdef12"),
        "preview-abcdef.png"
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "POST",
            "/users/@me/memes",
            json!({"url": "https://giphy.com/gifs/abc"})
        ),
        Plan::SaveMeme {
            source: MemeSource::Url("https://giphy.com/gifs/abc".into()),
            name: None
        }
    );
    let saved = SavedFile {
        file: "cat.png".into(),
        size: 10,
        content_type: "image/png".into(),
        modified_ms: 1_797_000_000_000,
        width: Some(4),
        height: Some(3),
        attachment_id: Some("a1".into()),
    };
    let meme = meme_json(&mut f.ids, ORIGIN, &saved);
    assert_eq!(meme["name"], "cat");
    assert_eq!(meme["user_id"], f.me);
    // The same mark as the attachment it came from, so the message shows
    // the picture as saved.
    assert_eq!(meme["content_hash"], media::content_hash("a1"));
    let id = meme["id"].as_str().unwrap().to_owned();
    assert_eq!(meme["url"], media::saved_url(ORIGIN, &id));
    assert_eq!(
        plan(
            &mut f.ids,
            "PATCH",
            &format!("/users/@me/memes/{id}"),
            json!({"name": "dog"})
        ),
        Plan::RenameMeme {
            file: "cat.png".into(),
            name: "dog".into()
        }
    );
    assert_eq!(
        plan(
            &mut f.ids,
            "DELETE",
            &format!("/users/@me/memes/{id}"),
            Value::Null
        ),
        Plan::DeleteMeme {
            file: "cat.png".into()
        }
    );
    // Other ids of kind Other are not saved media.
    let voice = Ids::snowflake(&mut f.ids, Kind::Other, "voice/session/1", 1);
    assert_eq!(
        status(plan(
            &mut f.ids,
            "DELETE",
            &format!("/users/@me/memes/{voice}"),
            Value::Null
        )),
        404
    );
}

#[test]
fn gifs_go_through_relays_backend_and_never_to_giphy_from_the_page() {
    let mut f = fixture();
    assert_eq!(
        plan(
            &mut f.ids,
            "GET",
            "/gifs/search?q=cats&locale=da",
            Value::Null
        ),
        Plan::Gifs(GifQuery::Search("cats".into()))
    );
    assert_eq!(
        body(plan(&mut f.ids, "GET", "/gifs/search?q=", Value::Null)),
        json!([])
    );
    assert_eq!(
        plan(&mut f.ids, "GET", "/gifs/trending", Value::Null),
        Plan::Gifs(GifQuery::Trending)
    );
    assert_eq!(
        status(plan(
            &mut f.ids,
            "POST",
            "/gifs/register-share",
            json!({"id": "x", "q": "cats"})
        )),
        204
    );
    let gifs = [GifItem {
        id: "abc123".into(),
        title: "Cat".into(),
        width: None,
        height: Some(150),
    }];
    let list = gifs_response(ORIGIN, &GifQuery::Trending, &gifs).body;
    assert_eq!(list[0]["url"], "https://giphy.com/gifs/abc123");
    assert_eq!(list[0]["src"], format!("{ORIGIN}/media/gifs/abc123"));
    assert_eq!(list[0]["height"], 150);
    assert!(!list.to_string().contains("giphy.com/media"));
    let featured = gifs_response(ORIGIN, &GifQuery::Featured, &gifs).body;
    assert_eq!(featured["categories"], json!([]));
    assert_eq!(featured["gifs"][0]["id"], "abc123");
    assert_eq!(
        gifs_response(ORIGIN, &GifQuery::Suggest("c".into()), &gifs).body,
        json!(["Cat"])
    );
}

#[test]
fn giphy_links_and_favourites() {
    assert_eq!(
        gif_id("https://giphy.com/gifs/funny-cat-abc123"),
        Some("abc123".into())
    );
    assert_eq!(
        gif_id("https://giphy.com/gifs/abc123?x=1"),
        Some("abc123".into())
    );
    for bad in [
        "http://giphy.com/gifs/abc",
        "https://giphy.com/gifs/",
        "https://giphy.com/gifs/a/b",
        "https://evil.com/gifs/abc",
        "https://giphy.com/gifs/a.b",
    ] {
        assert_eq!(gif_id(bad), None, "{bad}");
    }
    assert_eq!(gif_id(&gif_link("Xy9")), Some("Xy9".into()));
    let mut f = fixture();
    let resolved = body(plan(
        &mut f.ids,
        "POST",
        "/users/@me/favorite-gifs/resolve",
        json!({"urls": ["https://giphy.com/gifs/abc", "https://example.com/x.gif"]}),
    ));
    assert_eq!(resolved["entries"].as_array().unwrap().len(), 1);
    assert_eq!(
        resolved["entries"][0]["proxy_url"],
        format!("{ORIGIN}/media/gifs/abc")
    );
}

#[test]
fn saved_media_names_match_the_classic_window_and_keep_the_extension() {
    assert_eq!(
        saved_name("a1-b2c3d4e5f6", "cat pic?.png", None),
        "a1b2c3d4-cat pic_.png"
    );
    assert_eq!(saved_name("a1", "cat.png", Some("  my cat ")), "my cat.png");
    assert_eq!(saved_name("a1", "cat.png", Some("dog.png")), "dog.png");
    assert_eq!(saved_name("a1", "cat.png", Some("../x")), "_x.png");
    assert_eq!(saved_gif_name("abc"), "giphy-abc.gif");
    assert_eq!(renamed("a1b2-cat.GIF", "funny"), "funny.GIF");
    assert_eq!(renamed("noext", "x"), "x");
    assert_eq!(safe_file_name(" .. "), "media");
    assert_eq!(saved_content_type("x.JPG"), Some("image/jpeg"));
    assert_eq!(saved_content_type("x.mp4"), Some("video/mp4"));
    assert_eq!(saved_content_type("notes.txt"), None);
    assert_eq!(saved_content_type("noext"), None);
}
