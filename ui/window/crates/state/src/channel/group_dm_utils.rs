// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/GroupDmUtils.ts

use crate::app::user_limits::get_max_group_dm_recipients;
use crate::channel::channel::Channel;
use crate::channels;
use base::Id;
use std::collections::BTreeSet;
use std::rc::Rc;

fn most() -> usize {
    get_max_group_dm_recipients() as usize
}

pub fn get_max_group_dm_other_recipients() -> usize {
    most().saturating_sub(1)
}

pub fn get_group_dm_remaining_slots(channel: Option<&Channel>) -> usize {
    channel.map_or_else(most, |channel| most().saturating_sub(channel.recipient_ids.len() + 1))
}

pub fn is_group_dm_full(channel: Option<&Channel>) -> bool {
    channel.is_some_and(|channel| channel.recipient_ids.len() + 1 >= most())
}

/// Groups with exactly these people, the one spoken in last first.
pub fn get_duplicate_group_dm_channels(recipient_ids: &[Id], exclude_channel_id: Option<Id>) -> Vec<Rc<Channel>> {
    let people = |ids: &[Id]| ids.iter().copied().collect::<BTreeSet<Id>>();
    let asked = people(recipient_ids);
    let mut same: Vec<_> = channels()
        .get_private_channels()
        .iter()
        .filter(|channel| channel.is_group_dm() && !channel.recipient_ids.is_empty())
        .filter(|channel| Some(channel.id) != exclude_channel_id && people(&channel.recipient_ids) == asked)
        .cloned()
        .collect();
    same.sort_by_key(|channel| std::cmp::Reverse(channel.last_message_id.unwrap_or(channel.id)));
    same
}
