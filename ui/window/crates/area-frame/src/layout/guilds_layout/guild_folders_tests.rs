// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::layout::dnd::dnd_types::DragItemType;
use state::Guild;
use std::rc::Rc;

fn id(number: u64) -> Id {
    Id::parse(&number.to_string()).unwrap()
}

fn ids(numbers: &[u64]) -> Vec<Id> {
    numbers.iter().copied().map(id).collect()
}

fn folder(folder_id: i64, guilds: &[u64]) -> GuildFolder {
    new_folder(folder_id, ids(guilds))
}

/// 1, 2, [3, 4], 5
fn folders() -> Vec<GuildFolder> {
    vec![folder(-1, &[1, 2]), folder(7, &[3, 4]), folder(-1, &[5])]
}

fn organized(folders: &[GuildFolder]) -> Vec<OrganizedItem> {
    let guild = |id: Id| Rc::new(Guild { id, ..super::super::navigation_rows::tests::guild() });
    top_level_items(folders)
        .into_iter()
        .map(|item| match item {
            TopLevelItem::Guild(id) => OrganizedItem::Guild(guild(id)),
            TopLevelItem::Folder(folder) => {
                let guilds = folder.guild_ids.iter().copied().map(guild).collect();
                OrganizedItem::Folder { folder: Rc::new(folder), guilds }
            }
        })
        .collect()
}

fn drop_on(item: (&'static str, Option<i64>), target: (&'static str, Option<i64>), position: GuildDropPosition) -> Option<String> {
    let folders = folders();
    let item = GuildDragItem { kind: DragItemType::GuildItem, id: item.0.into(), is_folder: item.0.starts_with("folder-"), folder_id: item.1 };
    let result = GuildDropResult {
        target_id: target.0.into(),
        position,
        target_is_folder: target.0.starts_with("folder-"),
        target_folder_id: target.1,
    };
    let after = apply_guild_folder_drop(&folders, &organized(&folders), &item, &result)?;
    let shown = |folder: &GuildFolder| {
        let guilds: Vec<_> = folder.guild_ids.iter().map(Id::to_string).collect();
        format!("{}[{}]", id_of(folder).unwrap(), guilds.join(" "))
    };
    Some(after.iter().map(shown).collect::<Vec<_>>().join(" "))
}

use GuildDropPosition::{After, Before, Combine, Inside};

#[test]
fn a_drop_on_itself_changes_nothing() {
    assert_eq!(drop_on(("1", None), ("1", None), After), None);
}

#[test]
fn a_community_goes_into_a_folder() {
    assert_eq!(drop_on(("1", None), ("folder-7", None), Inside).unwrap(), "-1[2] 7[3 4 1] -1[5]");
}

#[test]
fn a_community_goes_to_a_place_in_a_folder() {
    assert_eq!(drop_on(("5", None), ("3", Some(7)), After).unwrap(), "-1[1 2] 7[3 5 4]");
    assert_eq!(drop_on(("4", Some(7)), ("3", Some(7)), Before).unwrap(), "-1[1 2] 7[4 3] -1[5]");
}

#[test]
fn two_communities_become_a_folder() {
    assert_eq!(drop_on(("1", None), ("5", None), Combine).unwrap(), "-1[2] 7[3 4] 8[5 1]");
    // The target is in a folder already.
    assert_eq!(drop_on(("1", None), ("3", None), Combine), None);
}

#[test]
fn a_community_leaves_its_folder() {
    assert_eq!(drop_on(("4", Some(7)), ("folder-7", None), Before).unwrap(), "-1[1 2 4] 7[3] -1[5]");
    assert_eq!(drop_on(("3", Some(7)), ("1", None), After).unwrap(), "-1[1 3 2] 7[4] -1[5]");
}

#[test]
fn the_last_one_beside_its_own_folder_takes_its_place() {
    let folders = vec![folder(-1, &[1]), folder(7, &[3]), folder(-1, &[5])];
    let after = move_guild_beside_folder(&folders, id(3), Some(7), Before).unwrap();
    assert_eq!(after, vec![folder(-1, &[1, 3, 5])]);
}

#[test]
fn rows_change_places() {
    assert_eq!(drop_on(("1", None), ("5", None), After).unwrap(), "-1[2] 7[3 4] -1[5 1]");
    assert_eq!(drop_on(("5", None), ("1", None), Before).unwrap(), "-1[5 1 2] 7[3 4]");
    assert_eq!(drop_on(("folder-7", None), ("1", None), After).unwrap(), "-1[1] 7[3 4] -1[2 5]");
    assert_eq!(drop_on(("1", None), ("folder-7", None), Before).unwrap(), "-1[2 1] 7[3 4] -1[5]");
}

#[test]
fn an_unknown_target_changes_nothing() {
    assert_eq!(drop_on(("1", None), ("99", None), After), None);
}
