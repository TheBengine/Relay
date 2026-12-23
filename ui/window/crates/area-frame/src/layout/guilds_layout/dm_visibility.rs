// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (DMChannelVisibilityController and the rows it gives)

//! Which direct messages stand in the rail: those with something unread, those
//! read a moment ago until they have slid out, and the one with a call.

use super::guild_list_dm_animation::DMListRow;
use crate::awaiting::rail;
use base::Id;
use rustc_hash::{FxHashMap, FxHashSet};
use state::slots::{ACTIVE_CALL, VOICE_CONNECTION};
use state::Channel;
use std::rc::Rc;
use ui::hooks_shared::Shared;
use ui::utils::later;
use view::prelude::*;

pub type Channels = Shared<Rc<Channel>>;

pub fn unread_dm_channels(dm_channels: &Channels) -> Channels {
    dm_channels.iter().filter(|channel| rail::has_unread_private_channel(channel.id)).cloned().collect()
}

pub fn resolve_pinned_call_channel(direct_messages_disabled: bool) -> Option<Rc<Channel>> {
    if direct_messages_disabled || !VOICE_CONNECTION.is_filled() || !ACTIVE_CALL.is_filled() {
        return None;
    }
    let voice = VOICE_CONNECTION.call(());
    let channel = state::channels().get_channel(voice.channel.filter(|_| voice.connected)?)?;
    ((channel.is_dm() || channel.is_group_dm()) && ACTIVE_CALL.call(channel.id)).then_some(channel)
}

/// First the ordered ones, then those that are leaving.
fn project_visible_channels(
    ordered_unread: &[Rc<Channel>],
    current: &[Rc<Channel>],
    unread_ids: &FxHashSet<Id>,
) -> (Vec<Rc<Channel>>, Vec<Id>) {
    let mut visible: FxHashSet<Id> = ordered_unread.iter().map(|channel| channel.id).collect();
    let mut channels = ordered_unread.to_vec();
    let mut leaving = Vec::new();
    for channel in current {
        if !unread_ids.contains(&channel.id) && visible.insert(channel.id) {
            leaving.push(channel.id);
            channels.push(channel.clone());
        }
    }
    (channels, leaving)
}

#[derive(Clone, Copy)]
pub struct DMChannelVisibility {
    pub visible_channels: State<Channels>,
    unread_ids: Ref<Rc<FxHashSet<Id>>>,
    removal_timers: Ref<FxHashMap<Id, Timer>>,
}

pub fn use_dm_channel_visibility(
    unread: &Channels,
    ordered_unread: &Channels,
    unread_ids: &Rc<FxHashSet<Id>>,
    removal_delay_ms: i32,
) -> DMChannelVisibility {
    let visibility = DMChannelVisibility {
        visible_channels: use_state(|| ordered_unread.clone()),
        unread_ids: use_ref(|| unread_ids.clone()),
        removal_timers: use_ref(FxHashMap::default),
    };
    visibility.unread_ids.set(unread_ids.clone());
    let lists = (ordered_unread.clone(), unread.clone());
    use_effect((removal_delay_ms, lists.clone()), move || {
        visibility.synchronize(&lists.0, &lists.1, removal_delay_ms);
    });
    use_effect((), move || move || visibility.removal_timers.set(FxHashMap::default()));
    visibility
}

impl DMChannelVisibility {
    fn synchronize(self, ordered_unread: &Channels, unread: &Channels, removal_delay_ms: i32) {
        let (visible, leaving) = self
            .visible_channels
            .with(|current| project_visible_channels(ordered_unread, current, &self.unread_ids.get()));
        for id in leaving {
            self.removal_timers.update(|timers| {
                timers.entry(id).or_insert_with(|| Timer::after(removal_delay_ms, move || self.remove(id)));
            });
        }
        self.visible_channels.set(visible.into());
        for channel in unread.iter() {
            self.cancel_removal(channel.id);
        }
    }

    pub fn remove(self, id: Id) {
        self.cancel_removal(id);
        if self.unread_ids.with(|unread| unread.contains(&id)) {
            return;
        }
        let kept = self.visible_channels.with(|channels| channels.iter().filter(|c| c.id != id).cloned().collect());
        self.visible_channels.set(kept);
    }

    fn cancel_removal(self, id: Id) {
        // This may be the timer's own call.
        later(self.removal_timers.update(|timers| timers.remove(&id)));
    }
}

pub fn dm_list_rows(
    pinned_call_channel: Option<Rc<Channel>>,
    channels: &[Rc<Channel>],
    unread_ids: &FxHashSet<Id>,
) -> Vec<DMListRow> {
    let pinned = pinned_call_channel.as_ref().map(|channel| channel.id);
    let call = pinned_call_channel.map(|channel| DMListRow { channel, voice_call_active: true, pending_removal: false });
    let others = channels.iter().filter(|channel| Some(channel.id) != pinned).map(|channel| DMListRow {
        channel: channel.clone(),
        voice_call_active: false,
        pending_removal: !unread_ids.contains(&channel.id),
    });
    call.into_iter().chain(others).collect()
}
