// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/SelectedChannel.ts

#[allow(unused_imports)]
use crate::channel::awaited::*;
use crate::navigation::navigation::{navigation, NavigationMode};
use crate::{channels, favorites, slots};
use base::constants::channel_constants::channel_types;
use base::{wire, Id};
use host::storage::UNAUTHENTICATED_SCOPE;
use rx::{Obs, ObsMap};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelVisit {
    pub channel_id: Id,
    pub guild_id: Id,
    pub timestamp: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelHistoryEntry {
    pub channel_id: Id,
    pub guild_id: Id,
}

const MAX_RECENTLY_VISITED_CHANNELS: usize = 20;
const RECENT_CHANNEL_HISTORY_LIMIT: usize = 12;
const VIEWED_CHANNEL_HISTORY_LIMIT: usize = 50;

#[derive(Default)]
pub struct SelectedChannelStore {
    selected_channel_ids: ObsMap<Id, Id>,
    recently_visited_channels: Obs<Vec<ChannelVisit>>,
    viewed_channel_history: RefCell<Vec<ChannelHistoryEntry>>,
    /// Where in it the window stands.
    viewed_channel_history_index: Cell<Option<usize>>,
    is_applying_viewed_channel_history: Cell<bool>,
}

fn is_stored_channel_navigable(channel_id: Id) -> bool {
    channels()
        .get_channel(channel_id)
        .is_none_or(|channel| !matches!(channel.kind, channel_types::GUILD_CATEGORY | channel_types::GUILD_LINK))
}

fn navigated_guild_id() -> Option<Id> {
    navigation().guild_id().or_else(|| navigation().pathname().starts_with("/channels/@favorites/").then_some(Id::FAVORITES))
}

impl SelectedChannelStore {
    /// The channel last opened in each community.
    pub fn selected_channel_ids(&self) -> &ObsMap<Id, Id> {
        &self.selected_channel_ids
    }
    pub fn recently_visited_channels(&self) -> Vec<ChannelVisit> {
        self.recently_visited_channels.get()
    }

    pub fn current_channel_id(&self) -> Option<Id> {
        let guild_id = navigation().guild_id()?;
        match navigation().channel_id() {
            Some(channel_id) => Some(channel_id).filter(|id| is_stored_channel_navigable(*id)),
            None => self.selected_channel_ids.get(&guild_id),
        }
    }

    pub fn sorted_recent_visits(&self) -> Vec<ChannelVisit> {
        let mut sorted = self.recently_visited_channels.get();
        sorted.sort_by(|a, b| b.timestamp.total_cmp(&a.timestamp));
        sorted
    }

    pub fn recent_channel_visits(&self) -> Vec<ChannelHistoryEntry> {
        let entry = |visit: ChannelVisit| ChannelHistoryEntry { channel_id: visit.channel_id, guild_id: visit.guild_id };
        self.sorted_recent_visits().into_iter().take(RECENT_CHANNEL_HISTORY_LIMIT).map(entry).collect()
    }

    pub fn select_channel(&self, guild_id: Option<Id>, channel_id: Option<Id>) {
        let Some(guild_id) = guild_id else { return };
        let Some(channel_id) = channel_id.filter(|id| is_stored_channel_navigable(*id)) else {
            self.remove_guild_selection(guild_id);
            return;
        };
        rx::batch(|| {
            self.selected_channel_ids.insert(guild_id, channel_id);
            self.update_recent_visit(guild_id, channel_id);
            self.record_viewed_channel(guild_id, channel_id);
        });
    }

    fn update_recent_visit(&self, guild_id: Id, channel_id: Id) {
        let now = base::time::now();
        self.recently_visited_channels.update(|list| {
            if let Some(visit) = list.iter_mut().find(|visit| visit.channel_id == channel_id && visit.guild_id == guild_id) {
                visit.timestamp = now;
                return;
            }
            list.push(ChannelVisit { channel_id, guild_id, timestamp: now });
            if list.len() > MAX_RECENTLY_VISITED_CHANNELS {
                list.sort_by(|a, b| b.timestamp.total_cmp(&a.timestamp));
                list.truncate(MAX_RECENTLY_VISITED_CHANNELS);
            }
        });
    }

    fn record_viewed_channel(&self, guild_id: Id, channel_id: Id) {
        if self.is_applying_viewed_channel_history.get() {
            return;
        }
        let entry = ChannelHistoryEntry { channel_id, guild_id };
        let mut history = self.viewed_channel_history.borrow_mut();
        let next = self.viewed_channel_history_index.get().map_or(0, |index| index + 1);
        if next > 0 && history.get(next - 1) == Some(&entry) {
            return;
        }
        history.truncate(next);
        history.push(entry);
        let over = history.len().saturating_sub(VIEWED_CHANNEL_HISTORY_LIMIT);
        history.drain(..over);
        self.viewed_channel_history_index.set(history.len().checked_sub(1));
    }

    /// One channel back (`-1`) or forward (`1`) among those looked at.
    pub fn navigate_viewed_channel_history(&self, direction: i32) -> bool {
        let history = self.viewed_channel_history.borrow().clone();
        let mut at = self.viewed_channel_history_index.get().map_or(-1, |index| index as i64);
        let (index, target) = loop {
            at += i64::from(direction);
            let Some((index, target)) = usize::try_from(at).ok().and_then(|index| Some((index, *history.get(index)?))) else {
                return false;
            };
            if is_stored_channel_navigable(target.channel_id) {
                break (index, target);
            }
        };
        self.viewed_channel_history_index.set(Some(index));
        self.is_applying_viewed_channel_history.set(true);
        let channel_id = Some(target.channel_id);
        match target.guild_id {
            Id::ME => navigation().navigate_to_dm(channel_id, None, NavigationMode::Push),
            Id::FAVORITES => navigation().navigate_to_favorites(channel_id, None, NavigationMode::Push),
            guild_id => navigation().navigate_to_guild(guild_id, channel_id, None, NavigationMode::Push),
        }
        self.is_applying_viewed_channel_history.set(false);
        true
    }

    pub fn clear_guild_selection(&self, guild_id: Id) {
        self.remove_guild_selection(guild_id);
    }

    pub fn get_navigable_selected_channel_id(&self, guild_id: Id) -> Option<Id> {
        let channel_id = self.selected_channel_ids.get(&guild_id)?;
        if is_stored_channel_navigable(channel_id) {
            return Some(channel_id);
        }
        self.remove_guild_selection(guild_id);
        None
    }

    pub fn handle_channel_delete(&self, channel: &wire::Channel) {
        let guild_id = channel.guild_id.or(Id::ME);
        if rx::untracked(|| self.selected_channel_ids.get(&guild_id)) == Some(channel.id) {
            self.remove_guild_selection(guild_id);
        }
    }

    fn remove_guild_selection(&self, guild_id: Id) {
        self.selected_channel_ids.remove(&guild_id);
    }

    pub fn get_validated_favorites_channel(&self) -> Option<Id> {
        let selected = self.get_navigable_selected_channel_id(Id::FAVORITES);
        if let Some(selected) = selected.filter(|id| favorites().is_channel_accessible(*id)) {
            return Some(selected);
        }
        for favorite in favorites().sorted_channels().iter() {
            let id = favorite.channel_id;
            if favorites().is_channel_accessible(id) && is_stored_channel_navigable(id) {
                self.select_channel(Some(Id::FAVORITES), Some(id));
                return Some(id);
            }
        }
        self.remove_guild_selection(Id::FAVORITES);
        None
    }

    pub fn reset(&self) {
        self.viewed_channel_history.borrow_mut().clear();
        self.viewed_channel_history_index.set(None);
        if slots::MARK_HISTORY_BOUNDARY.is_filled() {
            slots::MARK_HISTORY_BOUNDARY.call(());
        }
    }
}

rx::store!(pub fn selected_channel() -> SelectedChannelStore = SelectedChannelStore::default(););

pub fn start() {
    let store = selected_channel();
    let select_navigated_channel = || {
        if let (Some(guild_id), Some(channel_id)) = rx::untracked(|| (navigated_guild_id(), navigation().channel_id())) {
            store.select_channel(Some(guild_id), Some(channel_id));
        }
    };
    host::storage::persist("SelectedChannel")
        .field("selectedChannelIds", &store.selected_channel_ids)
        // A list from before `guildId` was kept cannot be read, and so is empty, as the source makes it.
        .field("recentlyVisitedChannels", &store.recently_visited_channels)
        .on_rehydrated(move |change| {
            if change.previous == UNAUTHENTICATED_SCOPE {
                select_navigated_channel();
            }
        })
        .start();
    select_navigated_channel();
    rx::reaction(|| (navigated_guild_id(), navigation().channel_id()), move |_, _| select_navigated_channel()).forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_back_and_forward() {
        let store = selected_channel();
        for id in [1, 2, 3] {
            store.select_channel(Some(Id(9)), Some(Id(id)));
            store.select_channel(Some(Id(9)), Some(Id(id)));
        }
        assert!(store.navigate_viewed_channel_history(-1));
        assert!(store.navigate_viewed_channel_history(-1));
        assert!(!store.navigate_viewed_channel_history(-1));
        assert_eq!(store.viewed_channel_history_index.get(), Some(0));
        // A new channel from here cuts off what was ahead.
        store.select_channel(Some(Id::ME), Some(Id(4)));
        assert!(!store.navigate_viewed_channel_history(1));
        assert_eq!(store.viewed_channel_history.borrow().len(), 2);
        assert_eq!(store.get_navigable_selected_channel_id(Id(9)), Some(Id(3)));
    }

    #[test]
    fn keeps_the_newest_visits() {
        let store = SelectedChannelStore::default();
        for id in 0..25 {
            store.update_recent_visit(Id(9), Id(id));
        }
        assert_eq!((store.recently_visited_channels().len(), store.recent_channel_visits().len()), (20, 12));
    }
}
