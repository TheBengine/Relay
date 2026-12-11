use super::*;
use crate::ids::IdMap;

const SCOPE: Scope<'static> = Scope {
    server_id: "srv",
    own_user_id: "u-me",
    now_ms: 1_800_000_000_000,
};

fn text_channel(id: &str, name: &str) -> Channel {
    Channel {
        id: id.into(),
        name: name.into(),
        kind: "text".into(),
        visibility: "public".into(),
        can_send: true,
        can_join: true,
        can_stream: true,
        ..Channel::default()
    }
}

fn info(channel: &str, kind: &str, parent: Option<&str>, archived: bool) -> ConversationInfo {
    ConversationInfo {
        channel_id: channel.into(),
        kind: kind.into(),
        owner_id: "u-bob".into(),
        parent_id: parent.map(Into::into),
        archived,
        member_ids: vec![],
    }
}

fn bootstrap() -> Bootstrap {
    let mut b: Bootstrap = serde_json::from_value(json!({"server_name": "S", "user": {"id": "u-me", "username": "me", "role": "member"}, "channels": [], "members": [], "voice_members": []})).unwrap();
    b.channels = vec![
        text_channel("general", "general"),
        text_channel("ideas", "ideas"),
        text_channel("t1", "Lunch plans"),
        text_channel("t2", "Old stuff"),
        text_channel("p1", "Show your desk"),
    ];
    b.conversations = vec![
        info("ideas", "forum", None, false),
        info("t1", "thread", Some("general"), false),
        info("t2", "thread", Some("general"), true),
        info("p1", "thread", Some("ideas"), false),
    ];
    b
}

fn ids() -> (tempfile::TempDir, IdMap) {
    let dir = tempfile::tempdir().unwrap();
    let map = IdMap::open(dir.path()).unwrap();
    (dir, map)
}

#[test]
fn conversation_kinds_get_fluxers_channel_types() {
    let b = bootstrap();
    assert_eq!(channel_type(&b, "t1"), Some(PUBLIC_THREAD));
    assert_eq!(channel_type(&b, "ideas"), Some(GUILD_FORUM));
    assert_eq!(channel_type(&b, "general"), None);
    assert!(is_thread(&b, "p1"));
    assert!(!is_thread(&b, "ideas"));
}

#[test]
fn a_thread_points_at_its_parent_and_owner() {
    let (_dir, mut map) = ids();
    let b = bootstrap();
    let thread = thread_json(&SCOPE, &mut map, &b, &b.conversations[1]).unwrap();
    assert_eq!(thread["type"], PUBLIC_THREAD);
    assert_eq!(thread["name"], "Lunch plans");
    assert_eq!(thread["parent_id"], SCOPE.channel_id(&mut map, "general"));
    assert_eq!(thread["owner_id"], SCOPE.user_id(&mut map, "u-bob"));
    assert_eq!(thread["thread_metadata"]["archived"], false);
    assert!(
        thread_json(&SCOPE, &mut map, &b, &b.conversations[0]).is_none(),
        "a forum is not a thread"
    );
    let active: Vec<String> = active_threads(&SCOPE, &mut map, &b)
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(active, ["Lunch plans", "Show your desk"]);
}

#[test]
fn lists_filter_by_parent_archive_and_name() {
    let (_dir, mut map) = ids();
    let b = bootstrap();
    let archived = list(
        &SCOPE,
        &mut map,
        &b,
        "general",
        &Filter {
            name: None,
            archived: Some(true),
            offset: 0,
            limit: 25,
        },
    );
    assert_eq!(archived["threads"].as_array().unwrap().len(), 1);
    assert_eq!(archived["threads"][0]["name"], "Old stuff");
    let search = list(
        &SCOPE,
        &mut map,
        &b,
        "general",
        &Filter {
            name: Some("LUNCH".into()),
            archived: None,
            offset: 0,
            limit: 25,
        },
    );
    assert_eq!(search["total_results"], 1);
    let paged = list(
        &SCOPE,
        &mut map,
        &b,
        "general",
        &Filter {
            name: None,
            archived: None,
            offset: 0,
            limit: 1,
        },
    );
    assert_eq!(paged["has_more"], true);
    let forum = list(
        &SCOPE,
        &mut map,
        &b,
        "ideas",
        &Filter {
            name: None,
            archived: Some(false),
            offset: 0,
            limit: 25,
        },
    );
    assert_eq!(forum["threads"][0]["name"], "Show your desk");
}

#[test]
fn bootstrap_changes_become_thread_events() {
    let (_dir, mut map) = ids();
    let before = bootstrap();
    let mut after = bootstrap();
    after.conversations[1].archived = true; // t1 archived
    after.conversations.remove(2); // t2 gone
    after.channels.push(text_channel("t3", "New one"));
    after
        .conversations
        .push(info("t3", "thread", Some("general"), false));
    let events = changes(&SCOPE, &mut map, &before, &after);
    let names: Vec<&str> = events.iter().map(|e| e.event).collect();
    assert_eq!(names, ["THREAD_UPDATE", "THREAD_CREATE", "THREAD_DELETE"]);
    assert_eq!(events[0].data["thread_metadata"]["archived"], true);
    assert_eq!(events[1].data["newly_created"], true);
    assert_eq!(events[2].data["id"], SCOPE.channel_id(&mut map, "t2"));
    assert!(changes(&SCOPE, &mut map, &before, &before).is_empty());
}

#[test]
fn guild_hook_moves_threads_out_of_the_channel_list() {
    let (_dir, mut map) = ids();
    let b = bootstrap();
    let channels: Vec<Value> = b
        .channels
        .iter()
        .map(|c| json!({"id": SCOPE.channel_id(&mut map, &c.id), "type": 0, "name": c.name}))
        .collect();
    let mut guild = json!({"id": "1", "channels": channels});
    adjust_guild(&SCOPE, &mut map, &b, &mut guild);
    let names: Vec<&str> = guild["channels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["general", "ideas"]);
    assert_eq!(guild["channels"][1]["type"], GUILD_FORUM);
    assert_eq!(guild["threads"].as_array().unwrap().len(), 2);
    // Without guild_id the client computes no permissions for a channel.
    let guild_id = SCOPE.guild_id(&mut map);
    for thread in guild["threads"].as_array().unwrap() {
        assert_eq!(thread["guild_id"], json!(guild_id));
    }
}
