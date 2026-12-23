// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/Favorites.ts

use crate::threads::thread_action_rules::is_sync_excluded_channel_id;
use crate::{channels, user_guild_settings};
use base::{Id, Str};
use host::synced::preferences::{FavoriteCategory as SentCategory, FavoriteChannel as SentChannel, FavoritesState};
use host::synced::{field, synced_field};
use rx::Obs;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct FavoriteChannel {
    pub channel_id: Id,
    /// `Id::ME` for a conversation.
    pub guild_id: Id,
    /// A category of the favourites.
    pub parent_id: Option<Str>,
    pub position: i32,
    pub nickname: Option<Str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FavoriteCategory {
    pub id: Str,
    pub name: Str,
    pub position: i32,
}

#[derive(Default)]
pub struct FavoritesStore {
    channels: Obs<Rc<[FavoriteChannel]>>,
    categories: Obs<Rc<[FavoriteCategory]>>,
    collapsed_categories: Obs<Rc<[Str]>>,
    hide_muted_channels: Obs<bool>,
    is_muted: Obs<bool>,
}

fn numbered_channels(channels: impl IntoIterator<Item = FavoriteChannel>) -> Rc<[FavoriteChannel]> {
    (0..).zip(channels).map(|(position, channel)| FavoriteChannel { position, ..channel }).collect()
}

fn numbered_categories(categories: impl IntoIterator<Item = FavoriteCategory>) -> Rc<[FavoriteCategory]> {
    (0..).zip(categories).map(|(position, category)| FavoriteCategory { position, ..category }).collect()
}

impl FavoritesStore {
    pub fn channels(&self) -> Rc<[FavoriteChannel]> {
        self.channels.get()
    }
    pub fn categories(&self) -> Rc<[FavoriteCategory]> {
        self.categories.get()
    }
    pub fn hide_muted_channels(&self) -> bool {
        self.hide_muted_channels.get()
    }
    pub fn is_muted(&self) -> bool {
        self.is_muted.get()
    }
    pub fn set_is_muted(&self, value: bool) {
        self.is_muted.set(value);
    }
    pub fn has_any_favorites(&self) -> bool {
        self.channels.with(|channels| !channels.is_empty())
    }

    pub fn sorted_categories(&self) -> Vec<FavoriteCategory> {
        let mut categories = self.categories.get().to_vec();
        categories.sort_by_key(|category| category.position);
        categories
    }

    pub fn sorted_channels(&self) -> Vec<FavoriteChannel> {
        let mut channels = self.channels.get().to_vec();
        channels.sort_by_key(|channel| channel.position);
        channels
    }

    pub fn get_channel(&self, channel_id: Id) -> Option<FavoriteChannel> {
        self.channels.with(|channels| channels.iter().find(|channel| channel.channel_id == channel_id).cloned())
    }

    pub fn get_channels_in_category(&self, category_id: Option<&str>) -> Vec<FavoriteChannel> {
        let mut channels = self.sorted_channels();
        channels.retain(|channel| channel.parent_id.as_deref() == category_id);
        channels
    }

    pub fn is_category_collapsed(&self, category_id: &str) -> bool {
        self.collapsed_categories.with(|collapsed| collapsed.iter().any(|id| id == category_id))
    }

    pub fn get_first_accessible_channel(&self) -> Option<FavoriteChannel> {
        self.sorted_channels().into_iter().find(|favorite| self.is_channel_accessible(favorite.channel_id))
    }

    pub fn is_channel_accessible(&self, channel_id: Id) -> bool {
        if self.get_channel(channel_id).is_none() {
            return false;
        }
        let Some(channel) = channels().get_channel(channel_id) else { return false };
        !(self.hide_muted_channels()
            && channel.guild_id.is_some()
            && user_guild_settings().is_category_or_channel_muted(channel.guild_id, channel.id))
    }

    pub fn add_channel(&self, channel_id: Id, guild_id: Id, parent_id: Option<Str>) {
        if is_sync_excluded_channel_id(Some(channel_id)) || self.get_channel(channel_id).is_some() {
            return;
        }
        let mut channels = self.channels.get().to_vec();
        let position = channels.len() as i32;
        channels.push(FavoriteChannel { channel_id, guild_id, parent_id, position, nickname: None });
        self.channels.set(channels.into());
    }

    pub fn remove_channel(&self, channel_id: Id) {
        if self.get_channel(channel_id).is_some() {
            let channels = self.channels.get();
            self.channels.set(numbered_channels(channels.iter().filter(|channel| channel.channel_id != channel_id).cloned()));
        }
    }

    fn change_channels(&self, change: impl Fn(&mut FavoriteChannel)) {
        let mut channels = self.channels.get().to_vec();
        channels.iter_mut().for_each(change);
        self.channels.set(channels.into());
    }

    pub fn set_channel_nickname(&self, channel_id: Id, nickname: Option<Str>) {
        self.change_channels(|channel| {
            if channel.channel_id == channel_id {
                channel.nickname = nickname.clone();
            }
        });
    }

    pub fn move_channel(&self, channel_id: Id, new_parent_id: Option<Str>, new_index_in_category: usize) {
        let mut sorted = self.sorted_channels();
        let Some(index) = sorted.iter().position(|channel| channel.channel_id == channel_id) else { return };
        let mut channel = sorted.remove(index);
        channel.parent_id = new_parent_id;
        let in_category: Vec<usize> =
            (0..).zip(&sorted).filter(|(_, other)| other.parent_id == channel.parent_id).map(|(index, _)| index).collect();
        let target = in_category.get(new_index_in_category).copied();
        let target = target.unwrap_or_else(|| in_category.last().map_or(sorted.len(), |last| last + 1));
        sorted.insert(target, channel);
        self.channels.set(numbered_channels(sorted));
    }

    pub fn create_category(&self, name: Str) -> Str {
        let id: Str = format!("favorite-category-{}", base::time::now() as u64).into();
        let mut categories = self.categories.get().to_vec();
        categories.push(FavoriteCategory { id: id.clone(), name, position: categories.len() as i32 });
        self.categories.set(categories.into());
        id
    }

    pub fn rename_category(&self, category_id: &str, name: Str) {
        let mut categories = self.categories.get().to_vec();
        if let Some(category) = categories.iter_mut().find(|category| category.id == category_id) {
            category.name = name;
            self.categories.set(categories.into());
        }
    }

    pub fn remove_category(&self, category_id: &str) {
        let categories = self.categories.get();
        if !categories.iter().any(|category| category.id == category_id) {
            return;
        }
        rx::batch(|| {
            self.change_channels(|channel| {
                if channel.parent_id.as_deref() == Some(category_id) {
                    channel.parent_id = None;
                }
            });
            self.set_category_collapsed(category_id, false);
            self.categories.set(numbered_categories(categories.iter().filter(|category| category.id != category_id).cloned()));
        });
    }

    pub fn move_category(&self, category_id: &str, new_index: usize) {
        let mut sorted = self.sorted_categories();
        let Some(index) = sorted.iter().position(|category| category.id == category_id) else { return };
        let category = sorted.remove(index);
        let new_index = if index < new_index { new_index - 1 } else { new_index };
        sorted.insert(new_index.min(sorted.len()), category);
        self.categories.set(numbered_categories(sorted));
    }

    fn set_category_collapsed(&self, category_id: &str, is_collapsed: bool) {
        let mut collapsed = self.collapsed_categories.get().to_vec();
        collapsed.retain(|id| id != category_id);
        if is_collapsed {
            collapsed.push(category_id.to_string().into());
        }
        self.collapsed_categories.set(collapsed.into());
    }

    pub fn toggle_category_collapsed(&self, category_id: &str) {
        self.set_category_collapsed(category_id, !self.is_category_collapsed(category_id));
    }

    pub fn set_hide_muted_channels(&self, value: bool) {
        self.hide_muted_channels.set(value);
    }
}

rx::store!(pub fn favorites() -> FavoritesStore = FavoritesStore::default(););

fn to_message(store: &FavoritesStore) -> FavoritesState {
    let channel = |channel: &FavoriteChannel| SentChannel {
        channel_id: channel.channel_id.to_string().into(),
        guild_id: channel.guild_id.to_string().into(),
        parent_id: channel.parent_id.clone(),
        position: channel.position,
        nickname: channel.nickname.clone(),
        ..Default::default()
    };
    let category = |category: &FavoriteCategory| SentCategory {
        id: category.id.clone(),
        name: category.name.clone(),
        position: category.position,
        ..Default::default()
    };
    FavoritesState {
        channels: store.channels.get().iter().map(channel).collect(),
        categories: store.categories.get().iter().map(category).collect(),
        collapsed_category_ids: store.collapsed_categories.get().to_vec(),
        hide_muted_channels: store.hide_muted_channels.get(),
        muted: store.is_muted.get(),
        ..Default::default()
    }
}

fn apply_message(store: &FavoritesStore, message: &FavoritesState) {
    let channel = |channel: &SentChannel| {
        Some(FavoriteChannel {
            channel_id: Id::parse(&channel.channel_id)?,
            guild_id: Id::parse(&channel.guild_id).unwrap_or(Id::ME),
            parent_id: channel.parent_id.clone(),
            position: channel.position,
            nickname: channel.nickname.clone(),
        })
    };
    let category = |category: &SentCategory| FavoriteCategory {
        id: category.id.clone(),
        name: category.name.clone(),
        position: category.position,
    };
    store.channels.set(message.channels.iter().filter_map(channel).collect());
    store.categories.set(message.categories.iter().map(category).collect());
    store.collapsed_categories.set(message.collapsed_category_ids.clone().into());
    store.hide_muted_channels.set(message.hide_muted_channels);
    store.is_muted.set(message.muted);
}

pub fn start() {
    synced_field(field::FAVORITES, favorites(), to_message, apply_message).start();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_and_travels() {
        let store = FavoritesStore::default();
        let category = store.create_category("c".into());
        for id in 1..=4 {
            store.add_channel(Id(id), Id::ME, (id > 2).then(|| category.clone()));
        }
        let order = || store.sorted_channels().iter().map(|channel| channel.channel_id.0).collect::<Vec<_>>();
        store.move_channel(Id(1), Some(category.clone()), 1);
        assert_eq!(order(), [2, 3, 1, 4]);
        store.move_channel(Id(3), None, 9);
        assert_eq!(order(), [2, 3, 1, 4]);
        store.move_channel(Id(2), Some(category.clone()), 9);
        assert_eq!(order(), [3, 1, 4, 2]);
        store.toggle_category_collapsed(&category);
        let message = to_message(&store);
        let other = FavoritesStore::default();
        assert!(host::synced::verify_roundtrip_stability(&other, to_message, apply_message, &message));
        assert!(other.is_category_collapsed(&category) && other.get_channels_in_category(Some(&category)).len() == 3);
        store.remove_category(&category);
        assert!(store.get_channels_in_category(None).len() == 4 && !store.is_category_collapsed(&category));
    }
}
