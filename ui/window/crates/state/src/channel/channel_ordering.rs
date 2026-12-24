// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ChannelShared.ts and packages/schema/src/domains/channel/GuildChannelOrdering.ts

use crate::channel::channel::Channel;
use base::constants::channel_constants::{channel_types, GUILD_TEXT_BASED_CHANNEL_TYPES};
use base::constants::thread_constants::THREAD_ONLY_CHANNEL_TYPES;
use base::Id;
use indexmap::IndexSet;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// `a.localeCompare(b)` of two ids, which the source keeps as texts.
pub fn compare_ids_as_text(a: Id, b: Id) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }
    a.to_string().cmp(&b.to_string())
}

pub fn compare_channel_position(a: &Channel, b: &Channel) -> Ordering {
    if a.position != b.position {
        return a.position.unwrap_or(0).cmp(&b.position.unwrap_or(0));
    }
    compare_ids_as_text(a.id, b.id)
}

pub fn filter_viewable_channels(channels: &[Rc<Channel>]) -> Vec<Rc<Channel>> {
    channels.iter().filter(|channel| GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind)).cloned().collect()
}

pub fn pick_default_guild_channel_id(
    guild_id: Id,
    channels: &[Rc<Channel>],
    selected_channel_id: Option<Id>,
    threads_active: bool,
) -> Option<Id> {
    let guild_channels: Vec<_> = channels.iter().filter(|channel| channel.guild_id == Some(guild_id)).cloned().collect();
    let viewable = filter_viewable_channels(&guild_channels);
    let thread_only: Vec<_> = guild_channels
        .into_iter()
        .filter(|channel| threads_active && THREAD_ONLY_CHANNEL_TYPES.contains(&channel.kind))
        .collect();
    if let Some(selected) = selected_channel_id {
        if viewable.iter().chain(&thread_only).any(|channel| channel.id == selected) {
            return Some(selected);
        }
    }
    let mut candidates = if viewable.is_empty() { thread_only } else { viewable };
    candidates.sort_by(|a, b| compare_channel_position(a, b));
    candidates.first().map(|channel| channel.id)
}

pub fn compare_channel_ordering(a: &Channel, b: &Channel) -> Ordering {
    a.position.unwrap_or(0).cmp(&b.position.unwrap_or(0)).then_with(|| compare_ids_as_text(a.id, b.id))
}

fn channel_layout_rank(kind: u32) -> u32 {
    match kind {
        channel_types::GUILD_TEXT
        | channel_types::GUILD_ANNOUNCEMENT
        | channel_types::GUILD_LINK
        | channel_types::GUILD_FORUM
        | channel_types::GUILD_MEDIA => 0,
        channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE => 1,
        _ => 2,
    }
}

/// Categories with their channels below them, text channels before voice channels.
pub fn sort_channels_for_ordering(channels: &[Rc<Channel>]) -> Vec<Rc<Channel>> {
    let known: HashSet<Id> = channels.iter().map(|channel| channel.id).collect();
    let mut children: HashMap<Id, Vec<Rc<Channel>>> = HashMap::new();
    let mut roots: Vec<Rc<Channel>> = Vec::new();
    for channel in channels {
        match channel.parent_id.filter(|parent| known.contains(parent)) {
            Some(parent) => children.entry(parent).or_default().push(channel.clone()),
            None => roots.push(channel.clone()),
        }
    }
    roots.sort_by(|a, b| compare_channel_ordering(a, b));
    let mut ordered: Vec<Rc<Channel>> = Vec::with_capacity(channels.len());
    for root in roots {
        let own = if root.is_guild_category() { children.remove(&root.id) } else { None };
        ordered.push(root);
        if let Some(mut own) = own {
            own.sort_by(|a, b| {
                channel_layout_rank(a.kind).cmp(&channel_layout_rank(b.kind)).then_with(|| compare_channel_ordering(a, b))
            });
            ordered.extend(own);
        }
    }
    let seen: HashSet<Id> = ordered.iter().map(|channel| channel.id).collect();
    let mut remaining: Vec<_> = channels.iter().filter(|channel| !seen.contains(&channel.id)).cloned().collect();
    remaining.sort_by(|a, b| compare_channel_ordering(a, b));
    ordered.extend(remaining);
    ordered
}

/// What moves together: a category takes its channels along.
pub fn compute_channel_move_block_ids(channels: &[Rc<Channel>], target_id: Id) -> IndexSet<Id> {
    let mut block = IndexSet::from([target_id]);
    if channels.iter().any(|channel| channel.id == target_id && channel.is_guild_category()) {
        block.extend(channels.iter().filter(|channel| channel.parent_id == Some(target_id)).map(|channel| channel.id));
    }
    block
}

pub fn compute_position_from_preceding_sibling_id(
    channels: &[Rc<Channel>],
    target_id: Id,
    desired_parent_id: Option<Id>,
    preceding_sibling_id: Option<Id>,
) -> Option<usize> {
    let Some(preceding) = preceding_sibling_id else { return Some(0) };
    let block = compute_channel_move_block_ids(channels, target_id);
    sort_channels_for_ordering(channels)
        .iter()
        .filter(|channel| channel.parent_id == desired_parent_id && !block.contains(&channel.id))
        .position(|channel| channel.id == preceding)
        .map(|index| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::{self, Field};

    fn channel(id: u64, kind: u32, position: i32, parent: Option<u64>) -> Rc<Channel> {
        Rc::new(Channel::new(&wire::Channel {
            id: Id(id),
            guild_id: Field::Is(Id(1)),
            r#type: Field::Is(kind),
            position: Field::Is(position),
            parent_id: parent.map(Id).into(),
            ..Default::default()
        }))
    }
    fn ids(channels: &[Rc<Channel>]) -> Vec<u64> {
        channels.iter().map(|channel| channel.id.0).collect()
    }
    fn list() -> Vec<Rc<Channel>> {
        vec![
            channel(30, channel_types::GUILD_VOICE, 0, Some(20)),
            channel(31, channel_types::GUILD_TEXT, 5, Some(20)),
            channel(20, channel_types::GUILD_CATEGORY, 1, None),
            channel(10, channel_types::GUILD_TEXT, 0, None),
            channel(21, channel_types::GUILD_CATEGORY, 2, None),
            channel(32, channel_types::GUILD_TEXT, 0, Some(99)),
        ]
    }

    #[test]
    fn orders_like_the_channel_list() {
        assert_eq!(ids(&sort_channels_for_ordering(&list())), [10, 32, 20, 31, 30, 21]);
        assert_eq!(compare_ids_as_text(Id(9), Id(10)), Ordering::Greater);
    }

    #[test]
    fn a_category_moves_with_its_channels() {
        let block: Vec<Id> = compute_channel_move_block_ids(&list(), Id(20)).into_iter().collect();
        assert_eq!(block, [Id(20), Id(30), Id(31)]);
        let after = |preceding: Option<u64>| compute_position_from_preceding_sibling_id(&list(), Id(20), None, preceding.map(Id));
        assert_eq!((after(None), after(Some(10)), after(Some(21)), after(Some(31))), (Some(0), Some(1), Some(2), None));
    }

    #[test]
    fn picks_the_first_channel() {
        assert_eq!(pick_default_guild_channel_id(Id(1), &list(), None, false), Some(Id(10)));
        assert_eq!(pick_default_guild_channel_id(Id(1), &list(), Some(Id(31)), false), Some(Id(31)));
        assert_eq!(pick_default_guild_channel_id(Id(2), &list(), Some(Id(31)), false), None);
    }
}
