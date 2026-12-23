// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelDisplayName.ts

use crate::channel::channel::Channel;
use crate::channel::channel_display_name_tracking::tracked_recipient_name_key;
use crate::channel::channel_ordering::compare_ids_as_text;
use crate::theme::script_font_loader::note_text;
use crate::{relationships, users, User};
use base::constants::channel_constants::channel_types;
use base::{tr, Id, Str};
use rx::{untracked, ObsMap};
use std::rc::Rc;

/// The names of groups that have none, made of the people in them.
#[derive(Default)]
pub struct ChannelDisplayNameStore {
    channel_snapshots: ObsMap<Id, Rc<Channel>>,
    display_names: ObsMap<Id, Str>,
}

fn friend_nickname(user_id: Id) -> Option<Str> {
    relationships().get_relationship(user_id)?.nickname.clone().filter(|name| !name.is_empty())
}

fn should_track_channel(channel: &Channel) -> bool {
    channel.kind == channel_types::GROUP_DM && channel.name.as_ref().is_none_or(|name| name.trim().is_empty())
}

fn get_base_name(user: &User, channel: &Channel) -> Str {
    channel.nicks.get(&user.id).cloned().or_else(|| friend_nickname(user.id)).unwrap_or_else(|| user.display_name())
}

fn get_user_display_name(channel: &Channel, user_id: Id) -> Option<Str> {
    let user = users().get_user(user_id)?;
    Some(get_base_name(&user, channel)).filter(|name| !name.is_empty())
}

fn compute_group_dm_display_name(channel: &Channel) -> Str {
    let current_user = users().get_current_user();
    let me = current_user.as_ref().map(|user| user.id);
    let mut others: Vec<Id> = channel.recipient_ids.iter().copied().filter(|id| Some(*id) != me).collect();
    let names: Vec<Str> = match others.len() {
        0 => {
            let own = current_user.map(|user| get_base_name(&user, channel)).filter(|name| !name.is_empty());
            return own.map_or_else(|| tr!("Unnamed group"), |name| tr!("{resolvedName}'s group", resolvedName = name));
        }
        1..=4 => {
            others.sort_by(|a, b| compare_ids_as_text(*b, *a));
            others.iter().filter_map(|id| get_user_display_name(channel, *id)).collect()
        }
        _ => Vec::new(),
    };
    if names.is_empty() {
        return tr!("Unnamed group");
    }
    names.iter().map(Str::as_str).collect::<Vec<_>>().join(", ").into()
}

impl ChannelDisplayNameStore {
    pub fn get_display_name(&self, channel_id: Id) -> Option<Str> {
        self.display_names.get(&channel_id)
    }
    pub fn clear(&self) {
        rx::batch(|| {
            self.channel_snapshots.clear();
            self.display_names.clear();
        });
    }
    pub fn sync_channel(&self, channel: &Rc<Channel>) {
        if !should_track_channel(channel) {
            self.remove_channel(channel.id);
            return;
        }
        rx::batch(|| {
            self.channel_snapshots.insert_always(channel.id, channel.clone());
            self.recompute_channel(channel);
        });
    }
    pub fn remove_channel(&self, channel_id: Id) {
        rx::batch(|| {
            self.channel_snapshots.remove(&channel_id);
            self.display_names.remove(&channel_id);
        });
    }
    fn recompute_all(&self) {
        rx::batch(|| self.channel_snapshots.values().iter().for_each(|channel| self.recompute_channel(channel)));
    }
    fn recompute_channel(&self, channel: &Channel) {
        let name = untracked(|| compute_group_dm_display_name(channel));
        note_text(&name);
        self.display_names.insert(channel.id, name);
    }
}

rx::store!(pub fn channel_display_name() -> ChannelDisplayNameStore = ChannelDisplayNameStore::default(););

pub fn start() {
    let store = channel_display_name();
    rx::reaction(
        || tracked_recipient_name_key(&store.channel_snapshots.values(), friend_nickname),
        |_, _| store.recompute_all(),
    )
    .forever();
}
