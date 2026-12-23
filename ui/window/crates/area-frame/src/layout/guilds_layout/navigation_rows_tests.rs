// SPDX-License-Identifier: AGPL-3.0-or-later

use super::super::scroll_targets::create_guild_target_rows;
use super::*;

pub fn guild() -> Guild {
    Guild::new(&Default::default())
}

fn guild_with(number: u64) -> Rc<Guild> {
    Rc::new(Guild { id: Id::parse(&number.to_string()).unwrap(), ..guild() })
}

fn items() -> Shared<OrganizedItem> {
    let folder = rail::GuildFolder {
        id: Some(7),
        name: None,
        color: None,
        flags: 0,
        icon: "folder".into(),
        guild_ids: Vec::new(),
    };
    let guilds = [guild_with(3), guild_with(4)].into();
    vec![OrganizedItem::Guild(guild_with(1)), OrganizedItem::Folder { folder: Rc::new(folder), guilds }].into()
}

const ALL: GuildNavigationVisibility =
    GuildNavigationVisibility { favorites_visible: true, add_guild_visible: true, help_visible: true };

fn rows(items: &Shared<OrganizedItem>, is_dragging: bool, visiting: &[Rc<Guild>]) -> Vec<GuildNavigationRow> {
    create_guild_navigation_rows(GuildNavigationRowsRequest {
        has_unavailable_guilds: false,
        is_dragging,
        organized_items: items,
        should_render_guild_list_items: true,
        visible_dm_list_rows: &Shared::default(),
        visibility: ALL,
        visiting_guilds: visiting,
    })
}

fn keys(rows: &[GuildNavigationRow]) -> Vec<&str> {
    rows.iter().map(|row| &*row.nav.key).collect()
}

/// The rows and gaps of the saved page community/general.html, with a folder more.
#[test]
fn rows_and_gaps_of_the_real_window() {
    let rows = rows(&items(), false, &[]);
    assert_eq!(keys(&rows), ["fluxer", "favorites", "divider", "organized:1", "organized:folder-7", "add-guild", "help"]);
    let gaps: Vec<bool> =
        (0..rows.len()).map(|index| has_gap_after(&rows[index].kind, rows.get(index + 1).map(|row| &row.kind))).collect();
    assert_eq!(gaps, [true, false, false, false, true, true, true]);
}

#[test]
fn a_drop_zone_while_dragging_and_the_visited_below() {
    let rows = rows(&items(), true, &[guild_with(9)]);
    assert_eq!(keys(&rows)[5..], ["bottom-drop-zone", "visiting-divider", "visiting:9", "add-guild", "help"]);
    assert!(!rows[5].nav.focusable && rows[7].nav.focusable);
}

#[test]
fn the_row_of_the_open_page() {
    let selected = |pathname: &str| selected_guild_navigation_key(pathname, &items(), &[], ALL);
    assert_eq!(selected("/channels/@me").as_deref(), Some("fluxer"));
    assert_eq!(selected("/channels/@favorites").as_deref(), Some("favorites"));
    assert_eq!(selected("/channels/1/12").as_deref(), Some("organized:1"));
    assert_eq!(selected("/channels/4").as_deref(), Some("organized:folder-7"));
    assert_eq!(selected("/channels/@me/55"), None);
}

#[test]
fn places_count_through_folders() {
    let indexes = guild_navigation_indexes(&items());
    assert_eq!(selected_guild_navigation_index("/channels/4/5", &indexes), Some(2));
    assert_eq!(selected_guild_navigation_index("/channels/@me", &indexes), None);
}

#[test]
fn a_closed_folder_stands_for_what_is_in_it() {
    let targets = create_guild_target_rows(&items(), &[]);
    assert_eq!(targets.len(), 2);
    assert_eq!(&*targets["folder-7"].row_key, "organized:folder-7");
    assert_eq!(targets["guild-1"].nested_index, None);
}
