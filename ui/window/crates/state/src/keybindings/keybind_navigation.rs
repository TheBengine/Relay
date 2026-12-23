// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/KeybindManager.ts

//! Going from community to community and channel to channel with keys.

use super::keybind_manager::KeybindManager;
use crate::channel::channel_organization::organize_channels;
use crate::messaging::channel_textarea_focus_utils::focus_channel_textarea_if_focus_lost;
use crate::messaging::dm_channel_utils::get_sorted_dm_channels;
use crate::navigation::navigation::{NavigationContext, NavigationMode};
use crate::navigation::navigation_commands::{deselect_guild, select_channel};
use crate::*;
use base::constants::channel_constants::channel_types;
use base::Id;
use std::rc::Rc;
use ui_base::accessibility::{focus_jump_section_if_focus_lost, JumpSection};

/// Forwards or backwards; behind the last comes the first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Next,
    Prev,
}
impl Direction {
    fn step(self, from: usize, count: usize) -> usize {
        match self {
            Direction::Next => (from + 1) % count,
            Direction::Prev => (from + count - 1) % count,
        }
    }
}

fn is_navigable_channel(channel: &Channel) -> bool {
    !matches!(channel.kind, channel_types::GUILD_CATEGORY | channel_types::GUILD_LINK)
}

fn first_channel_of(guild_id: Id) -> Option<Id> {
    let first = || channels().get_guild_channels(guild_id).iter().find(|channel| is_navigable_channel(channel)).map(|it| it.id);
    selected_channel().get_navigable_selected_channel_id(guild_id).or_else(first)
}

fn ordered_guilds() -> Vec<Rc<Guild>> {
    let listed = guild_list().guilds();
    if listed.is_empty() {
        return guilds().get_guilds();
    }
    listed.to_vec()
}

fn go_to_messages() {
    deselect_guild();
    focus_jump_section_if_focus_lost(JumpSection::Messages);
}

impl KeybindManager {
    pub fn navigate_to_channel(&self, guild_id: Option<Id>, channel_id: Id) {
        let guild_id = match channels().get_channel(channel_id) {
            Some(channel) => channel.guild_id.unwrap_or(Id::ME),
            None => match guild_id {
                Some(guild_id) => guild_id,
                None => return,
            },
        };
        select_channel(Some(guild_id), Some(channel_id), None, NavigationMode::Push);
        focus_channel_textarea_if_focus_lost(channel_id);
    }

    pub fn navigate_to_direct_messages(&self) {
        let channel_id = selected_channel().selected_channel_ids().get(&Id::ME);
        let known = channel_id.filter(|id| channels().get_channel(*id).is_some());
        match known.filter(|_| !runtime_config().direct_messages_disabled()) {
            Some(channel_id) => self.navigate_to_channel(Some(Id::ME), channel_id),
            None => go_to_messages(),
        }
    }

    pub fn navigate_to_last_community_channel(&self) {
        let guild_id = self.current_guild_id().or_else(|| selected_guild().last_selected_guild_id());
        if let Some(guild_id) = guild_id {
            if let Some(channel_id) = first_channel_of(guild_id) {
                self.navigate_to_channel(Some(guild_id), channel_id);
            }
        }
    }

    /// 0: direct messages; then the communities in the order of the list.
    pub fn navigate_to_guild_like_slot(&self, slot: usize) {
        let Some(place) = slot.checked_sub(1) else { return self.navigate_to_direct_messages() };
        if let Some(guild) = ordered_guilds().get(place) {
            if let Some(channel_id) = first_channel_of(guild.id) {
                self.navigate_to_channel(Some(guild.id), channel_id);
            }
        }
    }

    pub fn cycle_guild_like_slot(&self, direction: Direction) {
        let guilds = ordered_guilds();
        let current = self.current_guild_id();
        let place = guilds.iter().position(|guild| Some(guild.id) == current).map_or(0, |place| place + 1);
        ui_base::state::popouts().close_all_for_document(&view::dom::document());
        self.navigate_to_guild_like_slot(direction.step(place, guilds.len() + 1));
    }

    /// The channels of a community as they stand in its list, with the threads shown there.
    fn flatten_guild_channels_by_display_order(&self, guild_id: Id) -> Vec<Rc<Channel>> {
        let threads_active = thread_guilds().is_active(guild_id);
        let current_thread = self.current_channel_id().filter(|id| channel_threads().has_thread(*id));
        let open_thread = navigation().thread_id().or(current_thread);
        let mut flat = Vec::new();
        for group in organize_channels(&channels().get_guild_channels(guild_id)) {
            for channel in group.text_channels.into_iter().filter(|channel| is_navigable_channel(channel)) {
                let id = channel.id;
                flat.push(channel);
                if threads_active {
                    flat.extend(channel_threads().get_sidebar_threads(id, open_thread));
                }
            }
            flat.extend(group.voice_channels);
        }
        flat
    }

    fn cycle_direct_message_context(&self, direction: Direction) {
        let all = get_sorted_dm_channels(&channels().dm_channels(), users().current_user_id());
        let current = self.current_channel_id();
        let place = all.iter().position(|channel| Some(channel.id) == current).map_or(0, |place| place + 1);
        match direction.step(place, all.len() + 1).checked_sub(1).and_then(|place| all.get(place)) {
            Some(channel) => self.navigate_to_channel(Some(Id::ME), channel.id),
            None => go_to_messages(),
        }
    }

    fn next_channel(&self, all: &[Rc<Channel>], direction: Direction) -> Option<Rc<Channel>> {
        let current = self.current_channel_id();
        let next = match (all.iter().position(|channel| Some(channel.id) == current), direction) {
            (Some(place), _) => direction.step(place, all.len()),
            (None, Direction::Next) => 0,
            (None, Direction::Prev) => all.len().checked_sub(1)?,
        };
        all.get(next).cloned()
    }

    pub fn cycle_channel_in_current_context(&self, direction: Direction) {
        if navigation().context() == NavigationContext::Dm {
            return self.cycle_direct_message_context(direction);
        }
        let all = self.current_guild_id().map(|guild| self.flatten_guild_channels_by_display_order(guild));
        if let Some(target) = self.next_channel(&all.unwrap_or_default(), direction) {
            self.navigate_to_channel(target.guild_id, target.id);
        }
    }

    pub fn cycle_filtered_channel_in_current_guild(&self, wanted: impl Fn(Id) -> bool, direction: Direction) {
        let Some(guild_id) = self.current_guild_id() else { return };
        let mut all = self.flatten_guild_channels_by_display_order(guild_id);
        all.retain(|channel| wanted(channel.id));
        if let Some(target) = self.next_channel(&all, direction) {
            self.navigate_to_channel(Some(guild_id), target.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Direction::*;

    #[test]
    fn steps_go_around() {
        assert_eq!([Next.step(0, 3), Next.step(2, 3), Prev.step(0, 3), Prev.step(2, 3), Prev.step(0, 1)], [1, 0, 2, 1, 0]);
    }
}
