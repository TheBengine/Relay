// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadGuilds.ts

#[allow(unused_imports)]
use crate::channel::awaited::*;
use crate::channel::channel_delete::cleanup_channel_local_state;
use crate::navigation::{router_utils, routes};
use crate::{channel_threads, channels, forum_posts, forum_read_state, messaging_messages, navigation, slots, thread_panel};
use base::constants::thread_constants::THREAD_ONLY_CHANNEL_TYPES;
use base::{wire, Id};
use rx::{untracked, ObsSet};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The communities that have threads and forums.
#[derive(Default)]
pub struct ThreadGuildsStore {
    active_guild_ids: ObsSet<Id>,
    purged_thread_ids: RefCell<HashSet<Id>>,
    purged_by_guild: RefCell<HashMap<Id, Rc<[Id]>>>,
}

impl ThreadGuildsStore {
    pub fn any_active(&self) -> bool {
        !self.active_guild_ids.is_empty()
    }
    pub fn is_active(&self, guild_id: impl Into<Option<Id>>) -> bool {
        guild_id.into().is_some_and(|id| self.active_guild_ids.contains(&id))
    }
    pub fn guild_ids(&self) -> Vec<Id> {
        self.active_guild_ids.values()
    }

    pub fn handle_gateway_ready(&self, guilds: &[wire::GuildReady]) {
        rx::batch(|| {
            for guild_id in untracked(|| self.guild_ids()) {
                if !guilds.iter().any(|guild| guild.id == guild_id) {
                    self.deactivate(guild_id);
                }
            }
            for guild in guilds.iter().filter(|guild| !guild.unavailable.or(false)) {
                self.handle_guild(guild);
            }
            let at = untracked(|| (navigation().guild_id(), navigation().channel_id(), navigation().thread_id()));
            let (Some(guild_id), Some(channel_id), Some(_)) = at else { return };
            if untracked(|| self.is_active(guild_id)) {
                return;
            }
            let Some(guild) = guilds.iter().find(|guild| guild.id == guild_id && !guild.unavailable.or(false)) else { return };
            let channel = guild.channels.value().into_iter().flatten().find(|channel| channel.id == channel_id);
            let keep = channel.is_some_and(|channel| !THREAD_ONLY_CHANNEL_TYPES.contains(&channel.r#type.or(0)));
            router_utils::replace_with(routes::guild_channel(guild_id, keep.then_some(channel_id)));
        });
    }

    pub fn handle_guild(&self, guild: &wire::GuildReady) {
        if guild.threads.is_present() {
            self.activate(guild.id);
        } else if untracked(|| self.is_active(guild.id)) {
            self.deactivate(guild.id);
        }
    }

    pub fn handle_guild_delete(&self, guild_id: Id, unavailable: bool) {
        rx::batch(|| {
            channel_threads().handle_guild_removed(guild_id);
            if !unavailable {
                self.active_guild_ids.remove(&guild_id);
            }
        });
    }

    fn activate(&self, guild_id: Id) {
        if let Some(purged) = self.purged_by_guild.borrow_mut().remove(&guild_id) {
            self.purged_thread_ids.borrow_mut().retain(|id| !purged.contains(id));
        }
        self.active_guild_ids.insert(guild_id);
    }

    fn deactivate(&self, guild_id: Id) {
        self.active_guild_ids.remove(&guild_id);
        self.purge_guild(guild_id);
    }

    pub fn purge_guild(&self, guild_id: Id) {
        let known = |id: Id| untracked(|| channels().get_channel(id));
        let (at_guild, at_channel, at_thread) =
            untracked(|| (navigation().guild_id(), navigation().channel_id(), navigation().thread_id()));
        let open_thread = at_thread.or(at_channel).filter(|_| at_guild == Some(guild_id));
        let fallback = match at_thread {
            Some(_) => at_channel,
            None => open_thread.and_then(known).and_then(|thread| thread.parent_id),
        };
        rx::batch(|| {
            let target = untracked(|| thread_panel().create_target());
            if target.and_then(|target| known(target.parent_id)).is_some_and(|parent| parent.guild_id == Some(guild_id)) {
                thread_panel().close_create();
            }
            let thread_ids = channel_threads().purge_guild(guild_id);
            self.purged_thread_ids.borrow_mut().extend(thread_ids.iter());
            if !thread_ids.is_empty() {
                self.purged_by_guild.borrow_mut().insert(guild_id, thread_ids.clone());
            }
            let of_guild = untracked(|| channels().get_guild_channels(guild_id));
            for forum in of_guild.iter().filter(|channel| channel.is_thread_only()) {
                cleanup_channel_local_state(&forum.to_wire());
                forum_posts().purge_forum(forum.id, &thread_ids);
            }
            forum_read_state().purge_guild(guild_id);
            messaging_messages().handle_guild_threads_purged(guild_id);
            messaging_messages().handle_cleanup();
            if slots::CLOSE_MENUS.is_filled() {
                slots::CLOSE_MENUS.call(());
            }
            if open_thread.is_some_and(|id| thread_ids.contains(&id)) {
                let next = fallback.filter(|id| known(*id).is_some());
                router_utils::replace_with(routes::guild_channel(guild_id, next));
            }
        });
    }

    /// Something still arrives for a thread that is gone; `channel_id` is that of the event.
    pub fn is_purged_event(&self, channel_id: Option<Id>) -> bool {
        channel_id.is_some_and(|id| self.purged_thread_ids.borrow().contains(&id))
    }

    pub fn reset(&self) {
        self.active_guild_ids.clear();
        self.purged_thread_ids.borrow_mut().clear();
        self.purged_by_guild.borrow_mut().clear();
    }
}

rx::store!(pub fn thread_guilds() -> ThreadGuildsStore = ThreadGuildsStore::default(););
