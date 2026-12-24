// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/ChannelListContent.tsx: which groups and rows show

use super::channel_item::unread_state_of;
use super::channel_unread_state::*;
use crate::from_slots;
use base::Id;
use state::channel::channel_organization::ChannelGroup;
use state::{user_guild_settings, Channel};
use std::rc::Rc;

pub struct ResolvedChannelGroup {
    pub category: Option<Rc<Channel>>,
    pub is_collapsed: bool,
    /// Closed, with the channel one talks in still showing.
    pub connected_channel_in_group: bool,
    pub filtered_voice_channels: Vec<Rc<Channel>>,
    pub visible_text_channels: Vec<Rc<Channel>>,
    pub visible_voice_channels: Vec<Rc<Channel>>,
}

#[derive(Clone, Copy)]
pub struct ChannelListView {
    pub guild: Id,
    pub selected: Option<Id>,
    pub connected: Option<Id>,
    pub hide_muted_channels: bool,
    pub threads_active: bool,
}

/// `None`: nothing of it shows, not even its name.
pub fn resolve_group(group: &ChannelGroup, is_collapsed: bool, view: ChannelListView) -> Option<ResolvedChannelGroup> {
    let ChannelListView { guild, selected, connected, .. } = view;
    let is_muted = |id: Id| user_guild_settings().is_channel_directly_muted(Some(guild), id);
    let is_category_muted = group.category.as_ref().is_some_and(|category| is_muted(category.id));
    let survives = |channel: &Rc<Channel>, is_connected: bool| {
        if !view.hide_muted_channels {
            return true;
        }
        let is_channel_muted = is_muted(channel.id);
        should_show_channel_when_hiding_muted_channels(HiddenMutedChannelVisibility {
            is_category_muted,
            is_channel_muted,
            is_selected: Some(channel.id) == selected,
            is_connected,
            has_visible_unread: (is_category_muted || is_channel_muted) && unread_state_of(guild, channel).has_visible_unread,
        })
    };
    let is_connected = |channel: &Rc<Channel>| Some(channel.id) == connected;
    let text: Vec<_> = group.text_channels.iter().filter(|channel| survives(channel, false)).cloned().collect();
    let voice: Vec<_> = group.voice_channels.iter().filter(|channel| survives(channel, is_connected(channel))).cloned().collect();
    let shows_anything = !text.is_empty() || !voice.is_empty();
    let has_channels = !group.text_channels.is_empty() || !group.voice_channels.is_empty();
    if group.category.is_none() && !shows_anything
        || view.hide_muted_channels && !should_show_category_when_hiding_muted_channels(has_channels, shows_anything)
    {
        return None;
    }
    if !is_collapsed {
        return Some(ResolvedChannelGroup {
            category: group.category.clone(),
            is_collapsed,
            connected_channel_in_group: false,
            filtered_voice_channels: voice.clone(),
            visible_text_channels: text,
            visible_voice_channels: voice,
        });
    }
    let stays = |channel: &Rc<Channel>, is_connected: bool, thread_activity: (bool, bool)| {
        let unread = unread_state_of(guild, channel);
        should_show_channel_in_collapsed_category(CollapsedCategoryChannelVisibility {
            is_category_muted,
            is_selected: Some(channel.id) == selected,
            is_connected,
            has_visible_unread: unread.has_visible_unread || thread_activity.0,
            has_mentions: unread.has_mentions || thread_activity.1,
        })
    };
    let visible_text_channels = text.into_iter().filter(|channel| {
        let threads = if view.threads_active { from_slots::sidebar_thread_activity(channel.id) } else { (false, false) };
        stays(channel, false, threads)
    });
    let shown = voice.iter().filter(|channel| stays(channel, is_connected(channel), (false, false))).cloned();
    // The channel one is in comes first.
    let (mut visible_voice_channels, others): (Vec<_>, Vec<_>) = shown.partition(is_connected);
    let connected_channel_in_group = !visible_voice_channels.is_empty();
    visible_voice_channels.extend(others);
    Some(ResolvedChannelGroup {
        category: group.category.clone(),
        is_collapsed,
        connected_channel_in_group,
        visible_text_channels: visible_text_channels.collect(),
        visible_voice_channels,
        filtered_voice_channels: voice,
    })
}
