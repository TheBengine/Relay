// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildList.ts

use crate::guild::guild::Guild;
use base::constants::user_constants::UNCATEGORIZED_FOLDER_ID;
use base::{wire, Id};
use rx::Obs;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// STUB until `user_settings` has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuildFolder {
    pub id: Option<i64>,
    pub guild_ids: Vec<Id>,
}
pub trait UserSettingsPending {
    fn guild_folders(&self) -> Rc<[GuildFolder]> {
        Rc::default()
    }
}
impl UserSettingsPending for crate::user::user_settings::UserSettingsStore {}

#[derive(Clone, Debug, PartialEq)]
pub enum OrganizedItem {
    Folder { folder: GuildFolder, guilds: Vec<Rc<Guild>> },
    Guild(Rc<Guild>),
}

/// The communities in the order of the bar on the left.
#[derive(Default)]
pub struct GuildListStore {
    guilds: Obs<Rc<[Rc<Guild>]>>,
}

impl GuildListStore {
    pub fn guilds(&self) -> Rc<[Rc<Guild>]> {
        self.guilds.get()
    }

    pub fn handle_gateway_ready(&self, guilds: &[wire::GuildReady]) {
        rx::untracked(|| {
            let here = guilds.iter().filter(|guild| !guild.unavailable.or(false));
            let mut available: Vec<_> = here.filter_map(|guild| crate::guilds().get_guild(guild.id)).collect();
            sort_guilds(&mut available, &crate::user_settings().guild_folders());
            self.guilds.set(available.into());
        });
    }

    /// Something about this community is new; `unavailable` as the event says.
    pub fn handle_guild(&self, guild_id: Id, unavailable: bool) {
        if unavailable {
            return;
        }
        rx::untracked(|| {
            let Some(record) = crate::guilds().get_guild(guild_id) else { return };
            let mut next = self.guilds.get().to_vec();
            match next.iter_mut().find(|guild| guild.id == guild_id) {
                Some(known) if Rc::ptr_eq(known, &record) => return,
                Some(known) => *known = record,
                None => next.push(record),
            }
            sort_guilds(&mut next, &crate::user_settings().guild_folders());
            self.guilds.set(next.into());
        });
    }

    pub fn handle_guild_delete(&self, guild_id: Id, unavailable: bool) {
        let mut next = self.guilds.get_untracked().to_vec();
        let Some(index) = next.iter().position(|guild| guild.id == guild_id) else { return };
        let gone = next.remove(index);
        if unavailable {
            next.insert(index, Rc::new(Guild { unavailable: true, ..(*gone).clone() }));
        }
        self.guilds.set(next.into());
    }

    pub fn sort_guilds(&self) {
        rx::untracked(|| {
            let mut next = self.guilds.get().to_vec();
            sort_guilds(&mut next, &crate::user_settings().guild_folders());
            self.guilds.set(next.into());
        });
    }

    pub fn organized_guild_list(&self) -> Vec<OrganizedItem> {
        organize(&self.guilds.get(), &crate::user_settings().guild_folders())
    }

    pub fn visiting_guilds(&self) -> Vec<Rc<Guild>> {
        self.guilds.get().iter().filter(|guild| guild.visiting && !guild.unavailable).cloned().collect()
    }

    pub fn get_organized_guild_list(&self) -> Vec<OrganizedItem> {
        self.organized_guild_list()
    }
}

fn organize(guilds: &[Rc<Guild>], folders: &[GuildFolder]) -> Vec<OrganizedItem> {
    let members: HashMap<Id, &Rc<Guild>> =
        guilds.iter().filter(|guild| !guild.visiting).map(|guild| (guild.id, guild)).collect();
    let (mut result, mut placed, mut emitted) = (Vec::new(), HashSet::new(), HashSet::new());
    for folder in folders {
        let loose = folder.id == Some(UNCATEGORIZED_FOLDER_ID);
        if !loose && emitted.contains(&folder.id) {
            continue;
        }
        let mut inside = Vec::new();
        for id in folder.guild_ids.iter() {
            if let Some(guild) = members.get(id) {
                if placed.insert(*id) {
                    inside.push((*guild).clone());
                }
            }
        }
        if inside.is_empty() {
            continue;
        }
        emitted.insert(folder.id);
        if loose {
            result.extend(inside.into_iter().map(OrganizedItem::Guild));
        } else {
            result.push(OrganizedItem::Folder { folder: folder.clone(), guilds: inside });
        }
    }
    // Those in no folder stand above everything, the last one first.
    let unplaced = guilds.iter().rev().filter(|guild| !guild.visiting && !placed.contains(&guild.id) && !guild.unavailable);
    let mut all: Vec<_> = unplaced.cloned().map(OrganizedItem::Guild).collect();
    all.append(&mut result);
    all
}

fn sort_guilds(guilds: &mut [Rc<Guild>], folders: &[GuildFolder]) {
    let mut positions = HashMap::new();
    for id in folders.iter().flat_map(|folder| folder.guild_ids.iter()) {
        let next = positions.len();
        positions.entry(*id).or_insert(next);
    }
    guilds.sort_by(|a, b| match (positions.get(&a.id), positions.get(&b.id)) {
        (None, None) => compare_names(&a.name, &b.name),
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(a), Some(b)) => a.cmp(b),
    });
}

fn compare_names(a: &str, b: &str) -> Ordering {
    if cfg!(target_arch = "wasm32") {
        base::time::compare(a, b, "", "{}")
    } else {
        a.cmp(b)
    }
}

rx::store!(pub fn guild_list() -> GuildListStore = GuildListStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn guild(id: u64, name: &str) -> Rc<Guild> {
        Rc::new(Guild::new(&wire::Guild { id: Id(id), name: wire::Field::Is(name.to_owned().into()), ..Default::default() }))
    }
    fn folder(id: Option<i64>, guilds: &[u64]) -> GuildFolder {
        GuildFolder { id, guild_ids: guilds.iter().map(|id| Id(*id)).collect(), ..Default::default() }
    }
    fn shape(items: &[OrganizedItem]) -> Vec<Vec<u64>> {
        let ids = |item: &OrganizedItem| match item {
            OrganizedItem::Folder { guilds, .. } => [0].into_iter().chain(guilds.iter().map(|guild| guild.id.0)).collect(),
            OrganizedItem::Guild(guild) => vec![guild.id.0],
        };
        items.iter().map(ids).collect()
    }

    #[test]
    fn order_and_folders() {
        let folders = [folder(Some(-1), &[3]), folder(Some(8), &[1, 3, 77]), folder(Some(8), &[4]), folder(Some(-1), &[2])];
        let mut guilds = vec![guild(2, "b"), guild(1, "a"), guild(6, "z"), guild(5, "y"), guild(3, "c")];
        sort_guilds(&mut guilds, &folders);
        assert_eq!(guilds.iter().map(|guild| guild.id.0).collect::<Vec<_>>(), [5, 6, 3, 1, 2]);
        assert_eq!(shape(&organize(&guilds, &folders)), [vec![6], vec![5], vec![3], vec![0, 1], vec![2]]);
    }
}
