// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/CountedSetStateMachine.ts

//! How many people chose each thing (a reaction, an answer), whether you did, and who is known to have.

use base::{Id, Str};
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashSet};
use std::rc::Rc;

/// What is counted. The source's `CountedSetDescriptor`.
pub trait CountedItem: Clone + 'static {
    type Wire: Clone + 'static;
    fn key_of(&self) -> Str;
    fn same(&self, other: &Self) -> bool;
    fn to_wire(record: &CountedRecord<Self>) -> Self::Wire;
}

type Members = Rc<FxHashSet<Id>>;

#[derive(Clone, Debug)]
pub struct CountedRecord<K> {
    pub item: K,
    pub count: u32,
    pub me: bool,
    pub known_members: Members,
    pub removed_members: Members,
}

/// Never changed; a transition that changes nothing answers the same `Rc`.
pub type CountedMap<K> = Rc<IndexMap<Str, CountedRecord<K>, FxBuildHasher>>;

#[derive(Clone, Debug)]
pub struct CountedEntry<K> {
    pub item: K,
    pub count: u32,
    pub me: Option<bool>,
}

pub enum CountedSetEvent<'a, K> {
    Hydrate { entries: &'a [CountedEntry<K>], current_user_id: Option<Id> },
    Add { item: &'a K, user_id: Option<Id>, is_current_user: bool },
    Remove { item: &'a K, user_id: Option<Id>, is_current_user: bool },
    RemoveAll,
    RemoveItem { item: &'a K },
    TrackMembers { item: &'a K, user_ids: &'a [Id] },
    SetMine { items: &'a [K] },
}

fn with_record<K: Clone>(map: &CountedMap<K>, key: Str, record: Option<CountedRecord<K>>) -> CountedMap<K> {
    let mut next = (**map).clone();
    match record {
        Some(record) => {
            next.insert(key, record);
        }
        None => {
            next.shift_remove(&key);
        }
    }
    Rc::new(next)
}

fn with(members: &Members, user_id: Id) -> Members {
    let mut next = (**members).clone();
    next.insert(user_id);
    Rc::new(next)
}

fn without(members: &Members, user_id: Id) -> Members {
    if !members.contains(&user_id) {
        return members.clone();
    }
    Rc::new(members.iter().copied().filter(|member| *member != user_id).collect())
}

fn fresh<K>(item: K, count: u32, me: bool) -> CountedRecord<K> {
    CountedRecord { item, count, me, known_members: Rc::default(), removed_members: Rc::default() }
}

fn add_to_map<K: CountedItem>(map: &CountedMap<K>, item: &K, user_id: Option<Id>, is_current_user: bool) -> CountedMap<K> {
    let key = item.key_of();
    let existing = map.get(&key).cloned();
    let Some(user_id) = user_id else {
        let record = match existing {
            Some(existing) => CountedRecord { count: existing.count + 1, ..existing },
            None => fresh(item.clone(), 1, false),
        };
        return with_record(map, key, Some(record));
    };
    let Some(existing) = existing else {
        let known_members = with(&Rc::default(), user_id);
        return with_record(map, key, Some(CountedRecord { known_members, ..fresh(item.clone(), 1, is_current_user) }));
    };
    let was_removed = existing.removed_members.contains(&user_id);
    let me = existing.me || is_current_user;
    if existing.known_members.contains(&user_id) {
        if me == existing.me && !was_removed {
            return map.clone();
        }
        let removed_members = without(&existing.removed_members, user_id);
        return with_record(map, key, Some(CountedRecord { me, removed_members, ..existing }));
    }
    let record = CountedRecord {
        count: existing.count + 1,
        me,
        known_members: with(&existing.known_members, user_id),
        removed_members: without(&existing.removed_members, user_id),
        item: existing.item,
    };
    with_record(map, key, Some(record))
}

fn remove_from_map<K: CountedItem>(map: &CountedMap<K>, item: &K, user_id: Option<Id>, is_current_user: bool) -> CountedMap<K> {
    let key = item.key_of();
    let Some(existing) = map.get(&key).cloned() else { return map.clone() };
    let fewer = existing.count.saturating_sub(1);
    let Some(user_id) = user_id else {
        if fewer == 0 && !existing.me {
            return with_record(map, key, None);
        }
        let too_many = existing.known_members.len() > fewer as usize;
        let known_members = if too_many { Rc::default() } else { existing.known_members.clone() };
        return with_record(map, key, Some(CountedRecord { count: fewer, known_members, ..existing }));
    };
    let was_known = existing.known_members.contains(&user_id);
    let me = existing.me && !is_current_user;
    let known_members = without(&existing.known_members, user_id);
    if existing.removed_members.contains(&user_id) {
        if !was_known && !(is_current_user && existing.me) {
            return map.clone();
        }
        return with_record(map, key, Some(CountedRecord { me, known_members, ..existing }));
    }
    if !was_known && is_current_user && !existing.me {
        return map.clone();
    }
    if fewer == 0 {
        return with_record(map, key, None);
    }
    let removed_members = with(&existing.removed_members, user_id);
    with_record(map, key, Some(CountedRecord { count: fewer, me, known_members, removed_members, item: existing.item }))
}

fn hydrate_map<K: CountedItem>(map: &CountedMap<K>, wire: &[CountedEntry<K>], current_user_id: Option<Id>) -> CountedMap<K> {
    if wire.is_empty() {
        return if map.is_empty() { map.clone() } else { Rc::default() };
    }
    let mut next = IndexMap::default();
    for entry in wire.iter().filter(|entry| entry.count > 0) {
        let key = entry.item.key_of();
        let Some(before) = map.get(&key) else {
            next.insert(key, fresh(entry.item.clone(), entry.count, entry.me == Some(true)));
            continue;
        };
        let known = before.known_members.difference(&before.removed_members).copied();
        let known_members: Members = Rc::new(known.collect());
        // You took yours away, but the server had not heard of it when it wrote this.
        let was_removed = current_user_id.is_some_and(|me| before.removed_members.contains(&me));
        let pending = u32::from(was_removed && entry.me == Some(true));
        let record = CountedRecord {
            item: entry.item.clone(),
            count: (entry.count - pending).max(known_members.len() as u32),
            me: !was_removed && entry.me.unwrap_or(before.me),
            known_members,
            removed_members: before.removed_members.clone(),
        };
        next.insert(key, record);
    }
    if maps_equal(map, &next) {
        return map.clone();
    }
    Rc::new(next)
}

fn track_members_in_map<K: CountedItem>(map: &CountedMap<K>, item: &K, user_ids: &[Id]) -> CountedMap<K> {
    let key = item.key_of();
    let Some(existing) = map.get(&key).cloned() else { return map.clone() };
    if user_ids.iter().all(|user| existing.known_members.contains(user)) {
        return map.clone();
    }
    let known_members: Members = Rc::new(existing.known_members.iter().chain(user_ids).copied().collect());
    let count = existing.count.max(known_members.len() as u32);
    with_record(map, key, Some(CountedRecord { count, known_members, ..existing }))
}

fn set_mine_in_map<K: CountedItem>(map: &CountedMap<K>, items: &[K], current_user_id: Option<Id>) -> CountedMap<K> {
    let mine: IndexMap<Str, &K, FxBuildHasher> = items.iter().map(|item| (item.key_of(), item)).collect();
    let mut next = (**map).clone();
    let mut changed = false;
    for (key, record) in map.iter() {
        let me = mine.contains_key(key);
        if record.me == me {
            continue;
        }
        changed = true;
        if !me && record.count == 0 {
            next.shift_remove(key);
            continue;
        }
        let known_members = match current_user_id {
            Some(user) if !me => without(&record.known_members, user),
            _ => record.known_members.clone(),
        };
        next.insert(key.clone(), CountedRecord { me, known_members, ..record.clone() });
    }
    for (key, item) in mine {
        if !map.contains_key(&key) {
            changed = true;
            next.insert(key, fresh(item.clone(), 0, true));
        }
    }
    if changed {
        Rc::new(next)
    } else {
        map.clone()
    }
}

pub fn transition_counted_map<K: CountedItem>(
    map: &CountedMap<K>,
    event: &CountedSetEvent<K>,
    current_user_id: Option<Id>,
) -> CountedMap<K> {
    match event {
        CountedSetEvent::Hydrate { entries, current_user_id: known } => hydrate_map(map, entries, known.or(current_user_id)),
        CountedSetEvent::Add { item, user_id, is_current_user } => add_to_map(map, *item, *user_id, *is_current_user),
        CountedSetEvent::Remove { item, user_id, is_current_user } => remove_from_map(map, *item, *user_id, *is_current_user),
        CountedSetEvent::RemoveAll if map.is_empty() => map.clone(),
        CountedSetEvent::RemoveAll => Rc::default(),
        CountedSetEvent::RemoveItem { item } => {
            let key = item.key_of();
            if map.contains_key(&key) {
                with_record(map, key, None)
            } else {
                map.clone()
            }
        }
        CountedSetEvent::TrackMembers { item, user_ids } => track_members_in_map(map, *item, user_ids),
        CountedSetEvent::SetMine { items } => set_mine_in_map(map, items, current_user_id),
    }
}

/// As in the source, another order alone is no difference.
fn maps_equal<K: CountedItem>(
    a: &IndexMap<Str, CountedRecord<K>, FxBuildHasher>,
    b: &IndexMap<Str, CountedRecord<K>, FxBuildHasher>,
) -> bool {
    a.len() == b.len()
        && a.iter().all(|(key, left)| {
            b.get(key).is_some_and(|right| {
                left.count == right.count
                    && left.me == right.me
                    && left.item.same(&right.item)
                    && left.known_members == right.known_members
                    && left.removed_members == right.removed_members
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    type Map = CountedMap<u32>;
    const ME: Option<Id> = Some(Id(1));

    fn step(map: &Map, event: CountedSetEvent<u32>) -> Map {
        transition_counted_map(map, &event, ME)
    }
    fn add(map: &Map, user: u64) -> Map {
        step(map, CountedSetEvent::Add { item: &7, user_id: Some(Id(user)), is_current_user: user == 1 })
    }
    fn remove(map: &Map, user: u64) -> Map {
        step(map, CountedSetEvent::Remove { item: &7, user_id: Some(Id(user)), is_current_user: user == 1 })
    }
    fn hydrate(map: &Map, count: u32, me: Option<bool>) -> Map {
        step(map, CountedSetEvent::Hydrate { entries: &[CountedEntry { item: 7, count, me }], current_user_id: ME })
    }
    fn seen(map: &Map) -> Option<(u32, bool)> {
        map.get("7").map(|record| (record.count, record.me))
    }

    #[test]
    fn the_same_person_counts_once() {
        let map = add(&add(&Map::default(), 1), 2);
        assert_eq!(seen(&map), Some((2, true)));
        assert!(Rc::ptr_eq(&map, &add(&map, 1)), "the server's echo of my own");
        let map = remove(&map, 1);
        assert_eq!(seen(&map), Some((1, false)));
        assert!(Rc::ptr_eq(&map, &remove(&map, 1)), "removed twice");
        assert_eq!(seen(&remove(&map, 2)), None);
    }

    #[test]
    fn an_answer_older_than_my_removal() {
        let map = remove(&hydrate(&Map::default(), 3, Some(true)), 1);
        assert_eq!(seen(&map), Some((2, false)));
        assert_eq!(seen(&hydrate(&map, 3, Some(true))), Some((2, false)));
        assert_eq!(seen(&hydrate(&map, 2, None)), Some((2, false)));
        assert_eq!(seen(&add(&map, 1)), Some((3, true)));
        assert_eq!(seen(&hydrate(&map, 0, None)), None);
    }

    #[test]
    fn my_votes() {
        let map = step(&hydrate(&Map::default(), 2, None), CountedSetEvent::SetMine { items: &[7, 8] });
        assert_eq!((seen(&map), map["8"].count, map["8"].me), (Some((2, true)), 0, true));
        let none = step(&map, CountedSetEvent::SetMine { items: &[] });
        assert_eq!((seen(&none), none.len()), (Some((2, false)), 1));
        let anonymous = step(&map, CountedSetEvent::Remove { item: &8, user_id: None, is_current_user: false });
        assert!(anonymous["8"].me);
    }
}
