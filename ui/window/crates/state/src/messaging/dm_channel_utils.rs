// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/DmChannelUtils.ts

use crate::{relationships, user_pinned_dm, Channel};
use base::constants::channel_constants::channel_types;
use base::constants::user_constants::relationship_types;
use base::Id;
use std::cmp::Reverse;
use std::rc::Rc;

fn get_channel_sort_snowflake(channel: &Channel) -> Id {
    let base = channel.last_message_id.unwrap_or(channel.id);
    if channel.kind != channel_types::DM {
        return base;
    }
    let relationship = channel.recipient_ids.first().and_then(|id| relationships().get_relationship(*id));
    let friend = relationship.filter(|with| with.kind == relationship_types::FRIEND);
    friend.and_then(|friend| friend.since).map_or(base, |since| Id::at(since).max(base))
}

/// Pinned ones first, then the newest. Without the personal notes.
pub fn get_sorted_dm_channels(dm_channels: &[Rc<Channel>], current_user_id: Option<Id>) -> Vec<Rc<Channel>> {
    let pinned = user_pinned_dm().pinned_dms();
    let mut sorted: Vec<_> = dm_channels
        .iter()
        .filter(|channel| channel.kind != channel_types::DM_PERSONAL_NOTES && Some(channel.id) != current_user_id)
        .cloned()
        .collect();
    sorted.sort_by_cached_key(|channel| {
        let place = pinned.iter().position(|id| *id == channel.id);
        let newest = place.is_none().then(|| get_channel_sort_snowflake(channel));
        (place.unwrap_or(usize::MAX), Reverse(newest), channel.id.to_string())
    });
    sorted
}
