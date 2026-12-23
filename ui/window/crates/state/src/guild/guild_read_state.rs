// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildReadState.ts

//! The unread dot and the number of mentions of each community, and of the direct messages together (`None`).

use crate::forum::forum_read_state::has_forum_unread;
use crate::guild::guild_read_state_contribution_machine::{
    resolve_guild_read_state_contribution, GuildReadStateContribution, GuildReadStateContributionInput,
};
use crate::threads::thread_notification_utils::{get_thread_parent, is_thread_muted};
use crate::{
    advanced_settings, channel_threads, channels, guilds, read_states, thread_memberships, user_guild_settings, Channel,
};
use base::constants::channel_constants::GUILD_TEXT_BASED_CHANNEL_TYPES;
use base::constants::notification_constants::message_notifications;
use base::constants::thread_constants::{THREAD_CHANNEL_TYPES, THREAD_ONLY_CHANNEL_TYPES};
use base::{wire, Id};
use host::gateway::event;
use indexmap::{IndexMap, IndexSet};
use rx::{Obs, ObsMap, ObsSet};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

const PRIVATE_CHANNEL_SENTINEL: Id = Id::ME;

#[derive(Clone, Debug, Default, PartialEq)]
struct Summary {
    unread: bool,
    first_unread_channel_id: Option<Id>,
    mention_count: u32,
}

#[derive(Default)]
struct GuildReadStateEntry {
    summary: Obs<Summary>,
    mention_channels: RefCell<IndexSet<Id>>,
}

/// Each is its own.
impl PartialEq for GuildReadStateEntry {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

/// What a window that is put back shows until the real read states are known.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootStateGuildReadState {
    pub unread: bool,
    pub mention_count: u32,
    pub first_unread_channel_id: Option<Id>,
}

fn is_channel_muted_for_unread(channel: &Channel) -> bool {
    !channel.is_private() && user_guild_settings().is_muted_at_any_level(channel.guild_id, channel.id)
}

fn resolve_unread_badges_level(channel: &Channel) -> Option<i64> {
    if channel.is_private() {
        None
    } else if is_channel_muted_for_unread(channel) {
        Some(message_notifications::NO_MESSAGES)
    } else {
        user_guild_settings().resolved_guild_unread_badges_level(channel)
    }
}

fn get_thread_contribution(channel_id: Id) -> GuildReadStateContribution {
    let Some(thread) = channel_threads().get_thread(channel_id) else { return GuildReadStateContribution::default() };
    let Some(parent) = get_thread_parent(&thread) else { return GuildReadStateContribution::default() };
    let is_muted = is_thread_muted(&thread);
    let mut contribution = resolve_guild_read_state_contribution(GuildReadStateContributionInput {
        is_eligible_text_channel: true,
        is_private: false,
        unread_badges_level: resolve_unread_badges_level(&parent),
        is_muted_for_unread: is_muted,
        has_unread: read_states().has_unread(channel_id),
        mention_count: read_states().get_mention_count(channel_id),
    });
    contribution.unread_allowed &= thread_memberships().is_member(channel_id) && !is_muted;
    contribution
}

fn get_channel_contribution(channel: &Channel) -> GuildReadStateContribution {
    if THREAD_CHANNEL_TYPES.contains(&channel.kind) {
        return get_thread_contribution(channel.id);
    }
    let forum = THREAD_ONLY_CHANNEL_TYPES.contains(&channel.kind).then(|| channels().get_channel(channel.id)).flatten();
    let is_visiting = channel.guild_id.and_then(|id| guilds().get_guild(id)).is_some_and(|guild| guild.visiting);
    resolve_guild_read_state_contribution(GuildReadStateContributionInput {
        is_eligible_text_channel: (GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind) || forum.is_some()) && !is_visiting,
        is_private: channel.is_private(),
        unread_badges_level: resolve_unread_badges_level(channel),
        is_muted_for_unread: is_channel_muted_for_unread(channel),
        has_unread: forum.map_or_else(|| read_states().has_unread(channel.id), |forum| has_forum_unread(&forum)),
        mention_count: read_states().get_mention_count(channel.id),
    })
}

#[derive(Default)]
pub struct GuildReadStateStore {
    guild_states: ObsMap<Id, Rc<GuildReadStateEntry>>,
    unread_guild_ids: ObsSet<Id>,
    restored_guilds: RefCell<HashSet<Id>>,
    update_counter: Obs<u32>,
}

rx::store!(pub fn guild_read_state() -> GuildReadStateStore = GuildReadStateStore::default(););

impl GuildReadStateStore {
    pub fn version(&self) -> u32 {
        self.update_counter.get()
    }

    fn get_or_create(&self, id: Id) -> Rc<GuildReadStateEntry> {
        self.guild_states.get(&id).unwrap_or_else(|| {
            let state = Rc::new(GuildReadStateEntry::default());
            self.guild_states.insert_always(id, state.clone());
            state
        })
    }

    fn notify_change(&self) {
        self.update_counter.set(self.update_counter.get_untracked().wrapping_add(1));
    }

    fn is_restored(&self, id: Id) -> bool {
        self.restored_guilds.borrow().contains(&id)
    }

    fn set_summary(&self, id: Id, state: &GuildReadStateEntry, summary: Summary) {
        rx::batch(|| {
            if id != PRIVATE_CHANNEL_SENTINEL {
                if summary.unread {
                    self.unread_guild_ids.insert(id);
                } else {
                    self.unread_guild_ids.remove(&id);
                }
            }
            state.summary.set(summary);
            self.notify_change();
        });
    }

    fn recompute_channels(&self, guild_id: Option<Id>, channel_ids: &[Id]) -> bool {
        let id = guild_id.unwrap_or(PRIVATE_CHANNEL_SENTINEL);
        if self.is_restored(id) {
            return false;
        }
        let state = self.get_or_create(id);
        let previous = state.summary.get_untracked();
        let mut mention_channel_updates: IndexMap<Id, bool> = IndexMap::new();
        let mut found_unread = false;
        let mut should_clear_first_unread = false;
        let mut next_first_unread = previous.first_unread_channel_id;
        for channel_id in channel_ids {
            let Some(channel) = channels().get_channel(*channel_id) else {
                mention_channel_updates.insert(*channel_id, false);
                should_clear_first_unread |= next_first_unread == Some(*channel_id);
                continue;
            };
            if channel.guild_id != guild_id {
                self.recompute_channels(channel.guild_id, &[*channel_id]);
                continue;
            }
            let contribution = get_channel_contribution(&channel);
            mention_channel_updates.insert(*channel_id, contribution.mention_allowed);
            if guild_id.is_some() && !found_unread && contribution.unread_allowed {
                found_unread = true;
                next_first_unread = Some(*channel_id);
            } else if !contribution.unread_allowed && next_first_unread == Some(*channel_id) {
                should_clear_first_unread = true;
            }
        }
        if !found_unread && should_clear_first_unread {
            next_first_unread = None;
        }
        if previous.unread && !found_unread {
            return self.recompute_all(guild_id, false);
        }
        let mut mention_channels = state.mention_channels.borrow().clone();
        for (channel_id, mention_allowed) in &mention_channel_updates {
            if *mention_allowed {
                mention_channels.insert(*channel_id);
            } else {
                mention_channels.shift_remove(channel_id);
            }
        }
        let mention_total = mention_channels.iter().map(|channel_id| read_states().get_mention_count(*channel_id)).sum();
        state.mention_channels.replace(mention_channels);
        let next = Summary { unread: found_unread, first_unread_channel_id: next_first_unread, mention_count: mention_total };
        let changed = next != previous;
        if changed {
            self.set_summary(id, &state, next);
        }
        changed
    }

    fn recompute_all(&self, guild_id: Option<Id>, skip_if_muted: bool) -> bool {
        let id = guild_id.unwrap_or(PRIVATE_CHANNEL_SENTINEL);
        if self.is_restored(id) {
            return false;
        }
        let mut all: Vec<Rc<Channel>> = match guild_id {
            None => channels().get_private_channels().to_vec(),
            Some(guild_id) => {
                if skip_if_muted && user_guild_settings().is_whole_guild_muted(Some(guild_id)) {
                    return false;
                }
                channels().get_guild_channels(guild_id).to_vec()
            }
        };
        if let Some(guild_id) = guild_id {
            all.extend(channel_threads().get_guild_threads(guild_id));
        }
        let mut summary = Summary::default();
        let mut mention_channels = IndexSet::new();
        for channel in all {
            let contribution = get_channel_contribution(&channel);
            if contribution.mention_allowed {
                summary.mention_count += contribution.mention_count;
                mention_channels.insert(channel.id);
            }
            if !summary.unread && contribution.unread_allowed {
                summary.unread = true;
                summary.first_unread_channel_id = Some(channel.id);
            }
        }
        let state = self.get_or_create(id);
        state.mention_channels.replace(mention_channels);
        let changed = state.summary.get_untracked() != summary;
        if changed {
            self.set_summary(id, &state, summary);
        }
        changed
    }

    fn process_user_guild_settings_updates(&self) {
        for guild_id in user_guild_settings().consume_pending_guild_updates() {
            self.recompute_all(guild_id, false);
        }
    }

    fn recompute_all_read_states(&self) {
        self.recompute_all(None, false);
        for guild_id in guilds().get_guild_ids() {
            self.recompute_all(Some(guild_id), false);
        }
    }

    pub fn any_guild_unread(&self) -> bool {
        !self.unread_guild_ids.is_empty()
    }

    pub fn guild_is_unread(&self, guild_id: Id) -> bool {
        self.unread_guild_ids.contains(&guild_id)
    }

    /// `None`: of direct messages.
    pub fn mention_count_for_guild(&self, guild_id: Option<Id>) -> u32 {
        let state = self.guild_states.get(&guild_id.unwrap_or(PRIVATE_CHANNEL_SENTINEL));
        state.map_or(0, |state| state.summary.with(|summary| summary.mention_count))
    }

    pub fn mention_count_across_guilds(&self, exclude_private: bool) -> u32 {
        let counted = |id: &Id| !(exclude_private && *id == PRIVATE_CHANNEL_SENTINEL);
        self.guild_states.keys().into_iter().filter(counted).map(|id| self.mention_count_for_guild(Some(id))).sum()
    }

    pub fn guild_unread_ignoring_mute(&self, guild_id: Id) -> bool {
        let is_unread = |channel: &Rc<Channel>| {
            if THREAD_ONLY_CHANNEL_TYPES.contains(&channel.kind) {
                has_forum_unread(channel) || read_states().get_mention_count(channel.id) > 0
            } else {
                GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind) && read_states().is_unread_or_mentioned(channel.id)
            }
        };
        channels().get_guild_channels(guild_id).iter().any(is_unread)
            || channel_threads()
                .get_guild_thread_ids(guild_id)
                .iter()
                .any(|id| thread_memberships().is_member(*id) && read_states().is_unread_or_mentioned(*id))
    }

    /// By community; `Id::ME` for direct messages.
    pub fn capture_boot_state(&self) -> BTreeMap<Id, BootStateGuildReadState> {
        let ids = self.guild_states.keys();
        let capture = |id: Id| {
            let summary = self.guild_states.get(&id)?.summary.get();
            let Summary { unread, first_unread_channel_id, mention_count } = summary;
            Some((id, BootStateGuildReadState { unread, mention_count, first_unread_channel_id }))
        };
        ids.into_iter().filter_map(capture).collect()
    }

    pub fn restore_boot_state(&self, summaries: &BTreeMap<Id, BootStateGuildReadState>) {
        rx::batch(|| {
            self.guild_states.clear();
            self.unread_guild_ids.clear();
            self.restored_guilds.take();
            for (id, summary) in summaries {
                let BootStateGuildReadState { unread, mention_count, first_unread_channel_id } = *summary;
                self.get_or_create(*id).summary.set(Summary { unread, first_unread_channel_id, mention_count });
                if *id != PRIVATE_CHANNEL_SENTINEL && unread {
                    self.unread_guild_ids.insert(*id);
                }
                self.restored_guilds.borrow_mut().insert(*id);
            }
        });
    }

    pub fn complete_boot_state_guild(&self, guild_id: Option<Id>) {
        read_states().consume_pending_changes();
        self.restored_guilds.borrow_mut().remove(&guild_id.unwrap_or(PRIVATE_CHANNEL_SENTINEL));
        self.recompute_all(guild_id, false);
    }

    pub fn discard_boot_state(&self) {
        self.restored_guilds.take();
    }

    pub fn handle_gateway_ready(&self) {
        rx::batch(|| {
            let present: HashSet<Id> = guilds().get_guild_ids().into_iter().chain([PRIVATE_CHANNEL_SENTINEL]).collect();
            for id in self.guild_states.keys() {
                if !present.contains(&id) {
                    self.guild_states.remove(&id);
                    self.unread_guild_ids.remove(&id);
                }
            }
            self.recompute_all_read_states();
        });
    }

    pub fn handle_guild_create(&self, guild: &wire::GuildReady) {
        self.recompute_all(Some(guild.id), false);
    }

    pub fn handle_guild_delete(&self, event: &event::GuildDelete) {
        rx::batch(|| {
            self.guild_states.remove(&event.id);
            self.unread_guild_ids.remove(&event.id);
            self.notify_change();
        });
    }

    pub fn handle_generic_update(&self, channel_id: Id) {
        if let Some(channel) = channels().get_channel(channel_id) {
            self.recompute_channels(channel.guild_id, &[channel_id]);
        }
    }

    pub fn handle_window_focused(&self) {
        self.notify_change();
    }

    pub fn handle_guild_update(&self, guild_id: Id) {
        self.recompute_all(Some(guild_id), false);
    }

    pub fn handle_guild_member_update(&self, _user_id: Id, guild_id: Id) {
        self.recompute_all(Some(guild_id), false);
    }

    pub fn handle_channel_delete(&self, channel_id: Id) {
        self.handle_generic_update(channel_id);
    }

    pub fn handle_user_guild_settings_update(&self) {
        self.process_user_guild_settings_updates();
    }

    /// Calls at once and then after every change.
    pub fn subscribe(&'static self, callback: impl Fn() + 'static) -> rx::Disposer {
        rx::autorun(move || {
            self.version();
            rx::untracked(&callback);
        })
    }

    /// What changed in the read states since the last time.
    fn follow_read_states(&self) {
        let pending = read_states().consume_pending_changes();
        if pending.all {
            self.handle_gateway_ready();
            return;
        }
        let mut by_guild: IndexMap<Option<Id>, Vec<Id>> = IndexMap::new();
        for change in pending.changes {
            by_guild.entry(change.guild_id).or_default().push(change.channel_id);
        }
        rx::batch(|| {
            for (guild_id, ids) in by_guild {
                match guild_id {
                    None => self.recompute_all(None, false),
                    Some(_) => self.recompute_channels(guild_id, &ids),
                };
            }
        });
    }
}

pub fn start() {
    rx::reaction(|| read_states().version(), |_, _| guild_read_state().follow_read_states()).forever();
    rx::reaction(|| user_guild_settings().version(), |_, _| guild_read_state().process_user_guild_settings_updates()).forever();
    let customized = || advanced_settings().unread_badge_customization_enabled();
    rx::reaction(customized, |_, _| guild_read_state().recompute_all_read_states()).forever();
}
