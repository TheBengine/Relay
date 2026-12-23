// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

fn emoji(name: &'static str) -> ReactionEmoji {
    ReactionEmoji { name: name.into(), ..Default::default() }
}

#[test]
fn counts_reactions_once() {
    let store = forum_posts();
    store.set_first_message(&wire::Message { id: Id(7), channel_id: Id(7), content: Field::Is("a".into()), ..Default::default() });
    let first = || store.get_first_message(Id(7)).flatten().unwrap();
    let counts = || first().reactions.value().unwrap().iter().map(|one| (one.count, one.me.or(false))).collect::<Vec<_>>();
    store.handle_reaction(Id(7), Id(7), &emoji("x"), true, false);
    store.handle_reaction(Id(7), Id(7), &emoji("x"), true, true);
    store.handle_reaction(Id(7), Id(7), &emoji("x"), true, true);
    store.handle_reaction(Id(7), Id(7), &emoji("y"), true, false);
    assert_eq!(counts(), [(2, true), (1, false)]);
    store.handle_reaction(Id(7), Id(7), &emoji("x"), false, true);
    store.handle_reaction(Id(7), Id(7), &emoji("x"), false, true);
    store.handle_reaction(Id(7), Id(7), &emoji("y"), false, false);
    assert_eq!(counts(), [(1, false)]);
    let update = wire::Message { id: Id(7), channel_id: Id(7), pinned: Field::Is(true), ..Default::default() };
    store.handle_message_update(&update);
    assert_eq!((first().content.cloned(), first().pinned.cloned(), counts().len()), (Some("a".into()), Some(true), 1));
    store.handle_reaction_clear(Id(7), Id(7), None);
    assert!(counts().is_empty());
    store.handle_message_delete(Id(7), Id(7));
    assert_eq!(store.get_first_message(Id(7)), Some(None));
}

#[test]
fn waits_longer_each_time() {
    assert_eq!([0, 1, 5].map(|attempt| search_retry_delay_ms(Some(0.2), attempt)), [1000.0, 2000.0, 32000.0]);
    assert_eq!(search_retry_delay_ms(Some(5.0), 5), 60000.0);
    let search = Search {
        name: Some("a b"),
        tag_ids: &[Id(1), Id(2)],
        tag_setting: "match_all",
        archived: None,
        sort_by: "relevance",
        offset: 25,
    };
    let expected = "/channels/9/threads/search?name=a%20b&tag=1&tag=2&tag_setting=match_all&sort_by=relevance&sort_order=desc&limit=25&offset=25";
    assert_eq!(build_search_path(Id(9), search), expected);
}
