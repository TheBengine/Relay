// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ChannelMessages.ts (the static part)

//! The windows of the channels that were open last. Not observable: `messaging_messages().version()` tells of changes.

use super::ChannelMessages;
use crate::selected_channel;
use base::Id;
use indexmap::{IndexMap, IndexSet};
use rustc_hash::{FxBuildHasher, FxHashSet};
use std::cell::RefCell;
use std::rc::Rc;

const MAX_CHANNELS_IN_MEMORY: usize = 50;

#[derive(Default)]
struct Cache {
    channels: IndexMap<Id, Rc<ChannelMessages>, FxBuildHasher>,
    retained: FxHashSet<Id>,
    /// The one used longest ago first.
    accessed: IndexSet<Id, FxBuildHasher>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

impl Cache {
    fn mark_touched(&mut self, channel_id: Id) {
        self.accessed.shift_remove(&channel_id);
        self.accessed.insert(channel_id);
    }

    fn evict_if_needed(&mut self, selected: Option<Id>) {
        if self.accessed.len() != self.channels.len() {
            let Self { channels, accessed, .. } = self;
            accessed.retain(|id| channels.contains_key(id));
        }
        while self.channels.len() > MAX_CHANNELS_IN_MEMORY {
            let may_go = |id: &&Id| Some(**id) != selected && !self.retained.contains(*id);
            let candidate = self.accessed.iter().find(may_go).or_else(|| self.channels.keys().find(may_go)).copied();
            let Some(candidate) = candidate else { break };
            self.accessed.shift_remove(&candidate);
            self.channels.shift_remove(&candidate);
        }
    }
}

impl ChannelMessages {
    /// `forEach` of the source: those there at the start of the walk.
    pub fn all() -> Vec<Rc<ChannelMessages>> {
        CACHE.with_borrow(|cache| cache.channels.values().cloned().collect())
    }

    pub fn get_cached(channel_id: Id) -> Option<Rc<ChannelMessages>> {
        CACHE.with_borrow(|cache| cache.channels.get(&channel_id).cloned())
    }

    pub fn get_or_create(channel_id: Id) -> Rc<ChannelMessages> {
        let known = Self::get_cached(channel_id);
        let is_new = known.is_none();
        let messages = known.unwrap_or_else(|| Rc::new(ChannelMessages::new(channel_id)));
        let selected = if is_new { selected_channel().current_channel_id() } else { None };
        CACHE.with_borrow_mut(|cache| {
            if is_new {
                cache.channels.insert(channel_id, messages.clone());
                cache.evict_if_needed(selected);
            }
            cache.mark_touched(channel_id);
        });
        messages
    }

    pub fn clear(channel_id: Id) {
        CACHE.with_borrow_mut(|cache| {
            cache.channels.shift_remove(&channel_id);
            cache.retained.remove(&channel_id);
            cache.accessed.shift_remove(&channel_id);
        });
    }

    /// Its messages stay, however many other channels are opened.
    pub fn retain_channel(channel_id: Id) {
        CACHE.with_borrow_mut(|cache| {
            cache.retained.insert(channel_id);
            if cache.channels.contains_key(&channel_id) {
                cache.mark_touched(channel_id);
            }
        });
    }

    pub fn release_retained_channel(channel_id: Id) {
        CACHE.with_borrow_mut(|cache| cache.retained.remove(&channel_id));
    }

    pub fn is_retained(channel_id: Id) -> bool {
        CACHE.with_borrow(|cache| cache.retained.contains(&channel_id))
    }

    pub fn commit(messages: Rc<ChannelMessages>) -> Rc<ChannelMessages> {
        CACHE.with_borrow_mut(|cache| {
            cache.channels.insert(messages.channel_id, messages.clone());
            cache.mark_touched(messages.channel_id);
        });
        messages
    }
}
