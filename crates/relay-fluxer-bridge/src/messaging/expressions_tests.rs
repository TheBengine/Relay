use super::*;
use crate::ids::IdMap;

const PARTY: &str = "6f1c3a52-0d7e-4a34-9d0b-0b7c1c7f9a11";

fn image(kind: &str, name: &str, id: &str) -> MediaAsset {
    MediaAsset {
        id: id.into(),
        kind: kind.into(),
        name: name.into(),
        owner_id: "u-me".into(),
        version: 1,
        url: format!("/api/assets/{kind}/{name}"),
    }
}

fn assets() -> Vec<MediaAsset> {
    vec![
        image("emoji", "party", PARTY),
        image("sticker", "big_cat", "cat-1"),
        image("emoji", "a_name_of_thirty_one_characters", "long"),
    ]
}

struct Fixture {
    _dir: tempfile::TempDir,
    ids: IdMap,
    party: String,
    cat: String,
    other: String,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let mut ids = IdMap::open(dir.path()).unwrap();
    let mut flake = |kind, key: &str| Ids::snowflake(&mut ids, kind, key, 1_796_990_400_000);
    let party = flake(Kind::Emoji, &format!("srv/{PARTY}"));
    let cat = flake(Kind::Sticker, "srv/cat-1");
    let other = flake(Kind::Emoji, "elsewhere/e1");
    Fixture {
        _dir: dir,
        ids,
        party,
        cat,
        other,
    }
}

#[test]
fn a_community_emoji_leaves_as_relays_token_and_comes_back() {
    let f = fixture();
    let sent = format!("hi <:party:{}>!", f.party);
    let relay = to_relay(&sent, &f.ids, "srv", &assets());
    assert_eq!(relay, format!("hi <emoji:party:{PARTY}>!"));
    let (text, stickers) = to_fluxer(&relay, |kind, id| {
        assert_eq!((kind, id), ("emoji", PARTY));
        Some(f.party.clone())
    });
    assert_eq!(text, sent);
    assert!(stickers.is_empty());
}

#[test]
fn an_emoji_nobody_else_can_see_becomes_its_name() {
    let f = fixture();
    let text = format!("<:wave:{}> <a:gone:1>", f.other);
    assert_eq!(to_relay(&text, &f.ids, "srv", &assets()), ":wave: :gone:");
    let (text, _) = to_fluxer("<emoji:removed:x-1> bye", |_, _| None);
    assert_eq!(text, ":removed: bye");
}

#[test]
fn code_links_and_lookalikes_are_left_alone() {
    let f = fixture();
    for text in [
        format!("`<:party:{}>`", f.party),
        "a < b and <b> <:x> <:: > <".to_owned(),
        "https://example.org/<:party:1>".to_owned(),
    ] {
        assert_eq!(to_relay(&text, &f.ids, "srv", &assets()), text);
    }
    for text in ["`<emoji:party:x>`", "<emoji:party>", "<emoji:a:b:c>", "<æ"] {
        assert_eq!(to_fluxer(text, |_, _| Some("1".into())).0, text);
    }
}

#[test]
fn stickers_travel_in_the_text_and_show_beside_it() {
    let f = fixture();
    let all = assets();
    let send = |text: &str, ids: &[&str]| with_stickers(text, ids, &f.ids, "srv", &all);
    let relay = send("look", &[&f.cat]).unwrap();
    assert_eq!(relay, "look <sticker:big_cat:cat-1>");
    assert_eq!(send("", &[&f.cat]).unwrap(), "<sticker:big_cat:cat-1>");
    assert_eq!(send("look", &[]).unwrap(), "look");
    // An emoji is not a sticker.
    assert!(send("", &[&f.party]).is_none());

    let (text, stickers) = to_fluxer(&relay, |_, _| Some(f.cat.clone()));
    assert_eq!(text, "look");
    assert_eq!(
        stickers,
        [json!({"id": f.cat, "name": "big_cat", "animated": false})]
    );
    assert_eq!(sticker_tokens(&relay), ["<sticker:big_cat:cat-1>"]);
    assert!(sticker_tokens("`<sticker:big_cat:cat-1>` <emoji:a:b>").is_empty());
}

#[test]
fn a_community_emoji_reaction_is_stored_by_name_within_the_servers_limit() {
    let f = fixture();
    let all = assets();
    let relay = |emoji: &str| reaction_to_relay(emoji, &f.ids, "srv", &all);
    let stored = relay(&format!("party:{}", f.party)).unwrap();
    assert_eq!(stored, ":party:");
    assert_eq!(reaction_name(&stored), Some("party"));
    assert_eq!(relay(&format!("wave:{}", f.other)), None);
    assert_eq!(relay("party:1"), None);
    for plain in ["👍", ":", "::", ":a b:"] {
        assert_eq!(reaction_name(plain), None, "{plain}");
    }
}

#[test]
fn a_name_too_long_for_a_reaction_is_refused() {
    let mut f = fixture();
    let long = Ids::snowflake(&mut f.ids, Kind::Emoji, "srv/long", 1);
    let emoji = format!("a_name_of_thirty_one_characters:{long}");
    assert_eq!(reaction_to_relay(&emoji, &f.ids, "srv", &assets()), None);
}
