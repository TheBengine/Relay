// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (folders after a drop)

//! What the folders become when a community or a folder is dropped somewhere.

use super::navigation_rows::organized_item_key;
use super::rows::{GuildDragItem, GuildDropPosition, GuildDropResult};
use crate::awaiting::rail::{GuildFolder, OrganizedItem};
use base::constants::user_constants::{DEFAULT_GUILD_FOLDER_ICON, UNCATEGORIZED_FOLDER_ID};
use base::wire::Field;
use base::Id;

/// One place in the rail.
#[derive(Clone, PartialEq, Debug)]
enum TopLevelItem {
    Guild(Id),
    Folder(GuildFolder),
}

/// `None` for `folder-null` too, which then is the folder without an id.
fn folder_id_of_key(key: &str) -> Option<i64> {
    key.strip_prefix("folder-")?.parse().ok()
}

fn id_of(folder: &GuildFolder) -> Option<i64> {
    folder.id.value().copied()
}

fn next_folder_id(folders: &[GuildFolder]) -> i64 {
    folders.iter().filter_map(id_of).fold(0, i64::max) + 1
}

fn new_folder(id: i64, guild_ids: Vec<Id>) -> GuildFolder {
    GuildFolder {
        id: Field::Is(id),
        name: Field::Null,
        color: Field::Null,
        flags: Field::Is(0),
        icon: Field::Is(DEFAULT_GUILD_FOLDER_ICON.into()),
        guild_ids,
    }
}

fn top_level_items(folders: &[GuildFolder]) -> Vec<TopLevelItem> {
    let mut items = Vec::new();
    for folder in folders {
        if id_of(folder) == Some(UNCATEGORIZED_FOLDER_ID) {
            items.extend(folder.guild_ids.iter().copied().map(TopLevelItem::Guild));
        } else if !folder.guild_ids.is_empty() {
            items.push(TopLevelItem::Folder(folder.clone()));
        }
    }
    items
}

/// Communities side by side in no folder are one entry together.
fn folders_from(items: Vec<TopLevelItem>) -> Vec<GuildFolder> {
    let mut folders: Vec<GuildFolder> = Vec::new();
    let mut continues = false;
    for item in items {
        match item {
            TopLevelItem::Guild(id) => {
                match folders.last_mut().filter(|_| continues) {
                    Some(uncategorized) => uncategorized.guild_ids.push(id),
                    None => folders.push(new_folder(UNCATEGORIZED_FOLDER_ID, vec![id])),
                }
                continues = true;
            }
            TopLevelItem::Folder(folder) => {
                continues = false;
                if !folder.guild_ids.is_empty() {
                    folders.push(folder);
                }
            }
        }
    }
    folders
}

fn without_guild(folders: &[GuildFolder], guild: Id) -> Vec<GuildFolder> {
    let mut folders = folders.to_vec();
    for folder in &mut folders {
        folder.guild_ids.retain(|id| *id != guild);
    }
    folders.retain(|folder| !folder.guild_ids.is_empty());
    folders
}

fn insert_index(position: GuildDropPosition, target: usize) -> usize {
    if position == GuildDropPosition::After { target + 1 } else { target }
}

fn move_guild_into_folder(folders: &[GuildFolder], source: Id, target_folder: Option<i64>) -> Vec<GuildFolder> {
    let mut folders = without_guild(folders, source);
    for folder in folders.iter_mut().filter(|folder| id_of(folder) == target_folder) {
        folder.guild_ids.push(source);
    }
    folders
}

fn move_guild_within_folder(
    folders: &[GuildFolder],
    source: Id,
    target_folder: i64,
    target: Option<Id>,
    position: GuildDropPosition,
) -> Vec<GuildFolder> {
    let mut folders = without_guild(folders, source);
    for folder in folders.iter_mut().filter(|folder| id_of(folder) == Some(target_folder)) {
        let index = folder.guild_ids.iter().position(|id| Some(*id) == target);
        let index = index.map_or(folder.guild_ids.len(), |index| insert_index(position, index));
        folder.guild_ids.insert(index, source);
    }
    folders
}

fn combine_guilds_into_folder(folders: &[GuildFolder], source: Id, target: Id) -> Option<Vec<GuildFolder>> {
    let mut items = top_level_items(&without_guild(folders, source));
    let index = items.iter().position(|item| *item == TopLevelItem::Guild(target))?;
    items[index] = TopLevelItem::Folder(new_folder(next_folder_id(folders), vec![target, source]));
    Some(folders_from(items))
}

/// Out of its folder, next to a folder; that folder is gone if this was the last one in it.
fn move_guild_beside_folder(
    folders: &[GuildFolder],
    source: Id,
    target_folder: Option<i64>,
    position: GuildDropPosition,
) -> Option<Vec<GuildFolder>> {
    let place = |items: &[TopLevelItem]| {
        items.iter().position(|item| matches!(item, TopLevelItem::Folder(folder) if id_of(folder) == target_folder))
    };
    let original = place(&top_level_items(folders))?;
    let mut items = top_level_items(&without_guild(folders, source));
    let target = place(&items).unwrap_or(original.min(items.len()));
    items.insert(insert_index(position, target).min(items.len()), TopLevelItem::Guild(source));
    Some(folders_from(items))
}

fn move_guild_beside_guild(
    folders: &[GuildFolder],
    source: Id,
    target: Id,
    position: GuildDropPosition,
) -> Option<Vec<GuildFolder>> {
    let mut items = top_level_items(&without_guild(folders, source));
    let index = items.iter().position(|item| *item == TopLevelItem::Guild(target))?;
    items.insert(insert_index(position, index), TopLevelItem::Guild(source));
    Some(folders_from(items))
}

fn reorder_organized_item(
    organized_items: &[OrganizedItem],
    source_key: &str,
    target_key: &str,
    position: GuildDropPosition,
) -> Option<Vec<GuildFolder>> {
    let place = |key: &str| organized_items.iter().position(|item| organized_item_key(item) == key);
    let (old_index, target) = (place(source_key)?, place(target_key)?);
    let mut items: Vec<TopLevelItem> = organized_items
        .iter()
        .map(|item| match item {
            OrganizedItem::Folder { folder, .. } => TopLevelItem::Folder(GuildFolder::clone(folder)),
            OrganizedItem::Guild(guild) => TopLevelItem::Guild(guild.id),
        })
        .collect();
    let moved = items.remove(old_index);
    let target = if old_index < target { target - 1 } else { target };
    items.insert(insert_index(position, target), moved);
    Some(folders_from(items))
}

/// `None`: nothing changes.
pub fn apply_guild_folder_drop(
    folders: &[GuildFolder],
    organized_items: &[OrganizedItem],
    item: &GuildDragItem,
    result: &GuildDropResult,
) -> Option<Vec<GuildFolder>> {
    let GuildDropResult { target_id: target_key, position, target_is_folder, target_folder_id } = result;
    let (position, target_is_folder) = (*position, *target_is_folder);
    if item.id == *target_key {
        return None;
    }
    let is_relative = matches!(position, GuildDropPosition::Before | GuildDropPosition::After);
    let in_folder = |id: Option<i64>| id.filter(|id| *id != UNCATEGORIZED_FOLDER_ID);
    if let Some(source) = Id::parse(&item.id).filter(|_| !item.is_folder) {
        let target = Id::parse(target_key);
        if position == GuildDropPosition::Inside && target_is_folder {
            return Some(move_guild_into_folder(folders, source, folder_id_of_key(target_key)));
        }
        if let Some(target_folder) = in_folder(*target_folder_id).filter(|_| is_relative) {
            return Some(move_guild_within_folder(folders, source, target_folder, target, position));
        }
        if position == GuildDropPosition::Combine && !target_is_folder && target_folder_id.is_none() {
            return combine_guilds_into_folder(folders, source, target?);
        }
        if is_relative && in_folder(item.folder_id).is_some() {
            if target_is_folder {
                return move_guild_beside_folder(folders, source, folder_id_of_key(target_key), position);
            }
            if target_folder_id.is_none() {
                return move_guild_beside_guild(folders, source, target?, position);
            }
        }
    }
    reorder_organized_item(organized_items, &item.id, target_key, position)
}

#[cfg(test)]
#[path = "guild_folders_tests.rs"]
mod tests;
