// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ChannelShared.ts and packages/schema/src/domains/channel/GuildChannelOrdering.ts

use crate::channel::channel::Channel;
use base::constants::channel_constants::{channel_types, GUILD_TEXT_BASED_CHANNEL_TYPES};
use base::constants::thread_constants::THREAD_ONLY_CHANNEL_TYPES;
use base::Id;
use indexmap::{IndexMap, IndexSet};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuildChannelReorderErrorCode {
    TargetChannelNotFound,
    PrecedingChannelNotFound,
    CannotPositionRelativeToSelfBlock,
    PrecedingParentMismatch,
    ParentNotFound,
    ParentNotCategory,
    CategoriesCannotHaveParents,
    ParentNotInGuildList,
    PrecedingNotInGuildList,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuildChannelReorderOperation {
    pub channel_id: Id,
    /// `None`: stays where it is; `Some(None)`: out of every category.
    pub parent_id: Option<Option<Id>>,
    pub preceding_sibling_id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GuildChannelReorderPlan {
    pub ordered_channels: Vec<Rc<Channel>>,
    pub final_channels: Vec<Rc<Channel>>,
    pub desired_parent_by_id: IndexMap<Id, Option<Id>>,
    pub order_unchanged: bool,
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

pub fn compute_guild_channel_reorder_plan(
    channels: &[Rc<Channel>],
    operation: GuildChannelReorderOperation,
) -> Result<GuildChannelReorderPlan, GuildChannelReorderErrorCode> {
    use GuildChannelReorderErrorCode as Code;
    let ordered = sort_channels_for_ordering(channels);
    let find = |id: Id| ordered.iter().find(|channel| channel.id == id);
    let target = find(operation.channel_id).ok_or(Code::TargetChannelNotFound)?;
    let mut desired_parent = None;
    if target.is_guild_category() {
        if operation.parent_id.flatten().is_some() {
            return Err(Code::CategoriesCannotHaveParents);
        }
    } else {
        desired_parent = operation.parent_id.unwrap_or(target.parent_id);
    }
    if let Some(parent) = desired_parent {
        if !find(parent).ok_or(Code::ParentNotFound)?.is_guild_category() {
            return Err(Code::ParentNotCategory);
        }
    }
    let preceding = match operation.preceding_sibling_id {
        Some(id) => Some(find(id).ok_or(Code::PrecedingChannelNotFound)?),
        None => None,
    };
    let block = compute_channel_move_block_ids(&ordered, target.id);
    if let Some(preceding) = preceding {
        if block.contains(&preceding.id) {
            return Err(Code::CannotPositionRelativeToSelfBlock);
        }
        if preceding.parent_id != desired_parent {
            return Err(Code::PrecedingParentMismatch);
        }
    }
    let (moving, mut last): (Vec<_>, Vec<_>) = ordered.iter().cloned().partition(|channel| block.contains(&channel.id));
    let place = |id: Id| last.iter().position(|channel| channel.id == id);
    let at = match (preceding, desired_parent) {
        (Some(preceding), _) => {
            let start = place(preceding.id).ok_or(Code::PrecedingNotInGuildList)? + 1;
            let below = |channel: &&Rc<Channel>| preceding.is_guild_category() && channel.parent_id == Some(preceding.id);
            start + last.iter().skip(start).take_while(below).count()
        }
        (None, Some(parent)) => place(parent).ok_or(Code::ParentNotInGuildList)? + 1,
        (None, None) => 0,
    };
    last.splice(at..at, moving);
    let desired_parent_by_id = last
        .iter()
        .map(|channel| (channel.id, if channel.id == target.id { desired_parent } else { channel.parent_id }))
        .collect();
    let same_order = last.iter().map(|channel| channel.id).eq(ordered.iter().map(|channel| channel.id));
    let order_unchanged = same_order && target.parent_id == desired_parent;
    Ok(GuildChannelReorderPlan { final_channels: last, desired_parent_by_id, order_unchanged, ordered_channels: ordered })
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
    fn plans_moves() {
        let go = |channel_id, parent_id, preceding: Option<u64>| {
            let operation = GuildChannelReorderOperation {
                channel_id: Id(channel_id),
                parent_id,
                preceding_sibling_id: preceding.map(Id),
            };
            compute_guild_channel_reorder_plan(&list(), operation)
        };
        // A category moves with its channels, behind the span of the one before it.
        assert_eq!(ids(&go(20, None, Some(21)).unwrap().final_channels), [10, 32, 21, 20, 31, 30]);
        assert_eq!(ids(&go(21, None, Some(20)).unwrap().final_channels), [10, 32, 20, 31, 30, 21]);
        assert!(go(21, None, Some(20)).unwrap().order_unchanged);
        let into = go(10, Some(Some(Id(21))), None).unwrap();
        assert_eq!((ids(&into.final_channels), into.desired_parent_by_id[&Id(10)]), (vec![32, 20, 31, 30, 21, 10], Some(Id(21))));
        assert_eq!(go(20, None, Some(31)), Err(GuildChannelReorderErrorCode::CannotPositionRelativeToSelfBlock));
        assert_eq!(go(10, None, Some(31)), Err(GuildChannelReorderErrorCode::PrecedingParentMismatch));
        assert_eq!(go(10, Some(Some(Id(32))), None), Err(GuildChannelReorderErrorCode::ParentNotCategory));
    }

    #[test]
    fn picks_the_first_channel() {
        assert_eq!(pick_default_guild_channel_id(Id(1), &list(), None, false), Some(Id(10)));
        assert_eq!(pick_default_guild_channel_id(Id(1), &list(), Some(Id(31)), false), Some(Id(31)));
        assert_eq!(pick_default_guild_channel_id(Id(2), &list(), Some(Id(31)), false), None);
    }
}
