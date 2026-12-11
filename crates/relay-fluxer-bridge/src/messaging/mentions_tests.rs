use super::*;

fn user(id: &str) -> Option<(String, String)> {
    match id {
        "11" => Some(("u-bob".into(), "bob".into())),
        "12" => Some(("u-ann".into(), "ann.k".into())),
        _ => None,
    }
}

fn channel(id: &str) -> Option<String> {
    (id == "21").then(|| "general".into())
}

fn snowflake_of(name: &str) -> Option<String> {
    match name {
        "bob" => Some("11".into()),
        "ann.k" => Some("12".into()),
        _ => None,
    }
}

fn channel_of(name: &str) -> Option<String> {
    (name == "general").then(|| "21".into())
}

#[test]
fn fluxer_tokens_become_relay_names_and_ids() {
    let (text, ids) = to_relay("hi <@11> and <@!12>, see <#21> <@11>", user, channel);
    assert_eq!(text, "hi @bob and @ann.k, see #general @bob");
    assert_eq!(ids, ["u-bob", "u-ann"]);
}

#[test]
fn unknown_or_odd_tokens_are_left_alone() {
    let (text, ids) = to_relay("<@99> <@abc> <#22> a < b > c <@11", user, channel);
    assert_eq!(text, "<@99> <@abc> <#22> a < b > c <@11");
    assert!(ids.is_empty());
}

#[test]
fn code_and_links_keep_their_tokens() {
    let (text, ids) = to_relay(
        "`<@11>` ```\n<@11>\n``` https://x.y/<@11> <@11>",
        user,
        channel,
    );
    assert_eq!(text, "`<@11>` ```\n<@11>\n``` https://x.y/<@11> @bob");
    assert_eq!(ids, ["u-bob"]);
}

#[test]
fn relay_names_of_mentioned_people_become_tokens() {
    assert_eq!(
        to_fluxer(
            "hey @bob, @ann.k. and @carol in #general!",
            snowflake_of,
            channel_of
        ),
        "hey <@11>, <@12>. and @carol in <#21>!"
    );
}

#[test]
fn names_inside_words_code_and_links_stay_text() {
    assert_eq!(
        to_fluxer(
            "mail@bob `@bob` https://x.y/@bob #generalx @bobby",
            snowflake_of,
            channel_of
        ),
        "mail@bob `@bob` https://x.y/@bob #generalx @bobby"
    );
}

#[test]
fn round_trip_keeps_the_text() {
    let original = "(@bob) and @ann.k: #general";
    let (relay, _) = to_relay(
        &to_fluxer(original, snowflake_of, channel_of),
        user,
        channel,
    );
    assert_eq!(relay, original);
}
