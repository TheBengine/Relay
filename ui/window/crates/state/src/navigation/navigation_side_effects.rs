// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/NavigationSideEffects.ts

#[allow(unused_imports)]
use crate::channel::awaited::*;
use crate::forum::forum_channel_utils::get_post_forum;
use crate::messaging::messaging_messages::PendingJumpDispatch;
use crate::threads::thread_commands::ensure_thread_loaded;
use crate::{channels, initialization, messaging_messages, navigation, read_states, slots, thread_guilds, thread_panel};
use base::constants::jump_constants::jump_types;
use base::Id;
use host::log::Logger;
use rx::untracked;
use std::cell::Cell;

const LOGGER: Logger = Logger::new("NavigationSideEffects");

fn is_unopened_post(channel_id: Id) -> bool {
    untracked(|| {
        let channel = channels().get_channel(channel_id);
        channel.is_some_and(|channel| get_post_forum(&channel).is_some()) && read_states().ack_message_id(channel_id).is_none()
    })
}

fn select_channel_messages(guild_id: Option<Id>, channel_id: Id, message_id: Option<Id>) {
    if message_id.is_none() && is_unopened_post(channel_id) {
        let jump = PendingJumpDispatch {
            message_id: channel_id,
            flash: Some(false),
            jump_type: Some(jump_types::INSTANT),
            ..Default::default()
        };
        messaging_messages().set_pending_jump_dispatch(channel_id, jump);
        messaging_messages().handle_channel_select(guild_id, Some(channel_id), Some(channel_id));
        return;
    }
    messaging_messages().handle_channel_select(guild_id, Some(channel_id), message_id);
}

fn tell_notifications(channel_id: Id) {
    if slots::NOTIFICATIONS_OF_CHANNEL_SEEN.is_filled() {
        slots::NOTIFICATIONS_OF_CHANNEL_SEEN.call(channel_id);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Route {
    guild_id: Option<Id>,
    channel_id: Option<Id>,
    message_id: Option<Id>,
    thread_id: Option<Id>,
    thread_message_id: Option<Id>,
    threads_active: bool,
    stale: bool,
}

fn route() -> Route {
    let at = navigation();
    let (guild_id, thread_id) = (at.guild_id(), at.thread_id());
    Route {
        guild_id,
        channel_id: at.channel_id(),
        message_id: at.message_id(),
        thread_id,
        thread_message_id: at.thread_message_id(),
        threads_active: thread_id.is_some() && thread_guilds().is_active(guild_id),
        stale: initialization().is_stale(),
    }
}

type ThreadKey = Option<(Id, Option<Id>)>;

#[derive(Default)]
pub struct NavigationSideEffectsStore {
    last_channel_id: Cell<Option<Id>>,
    last_message_id: Cell<Option<Id>>,
    last_thread_key: Cell<ThreadKey>,
    running: Cell<bool>,
}

impl NavigationSideEffectsStore {
    pub fn initialize(&'static self) {
        if self.running.replace(true) {
            return;
        }
        self.follow(untracked(route));
        rx::reaction(route, |route, _| self.follow(route)).forever();
    }

    fn follow(&self, route: Route) {
        if route.stale {
            return;
        }
        rx::batch(|| {
            self.handle_route_change(route.guild_id, route.channel_id, route.message_id);
            let thread_id = route.thread_id.filter(|_| route.threads_active);
            self.handle_thread_route_change(route.guild_id, thread_id, route.thread_message_id);
        });
    }

    fn handle_route_change(&self, guild_id: Option<Id>, channel_id: Option<Id>, message_id: Option<Id>) {
        if channel_id == self.last_channel_id.get() && message_id == self.last_message_id.get() {
            return;
        }
        self.last_channel_id.set(channel_id);
        self.last_message_id.set(message_id);
        if untracked(|| thread_panel().create_target()).is_some_and(|target| Some(target.parent_id) != channel_id) {
            thread_panel().close_create();
        }
        let Some(channel_id) = channel_id else { return };
        LOGGER.debug(format!("Route change: guild={guild_id:?}, channel={channel_id}, message={message_id:?}"));
        select_channel_messages(guild_id, channel_id, message_id);
        tell_notifications(channel_id);
    }

    pub fn reset(&self) {
        self.last_channel_id.set(None);
        self.last_message_id.set(None);
        self.last_thread_key.set(None);
    }

    pub fn handle_gateway_ready(&self) {
        let at = untracked(route);
        let Some(thread_id) = at.thread_id.filter(|_| !at.stale) else { return };
        if untracked(|| channels().get_channel(thread_id)).is_some() {
            return;
        }
        self.last_thread_key.set(None);
        self.handle_thread_route_change(at.guild_id, Some(thread_id).filter(|_| at.threads_active), at.thread_message_id);
    }

    fn handle_thread_route_change(&self, guild_id: Option<Id>, thread_id: Option<Id>, message_id: Option<Id>) {
        let key = thread_id.map(|id| (id, message_id));
        if key == self.last_thread_key.replace(key) {
            return;
        }
        let (Some(guild_id), Some(thread_id)) = (guild_id, thread_id) else { return };
        view::spawn(async move {
            if !ensure_thread_loaded(guild_id, thread_id).await || navigation().thread_id() != Some(thread_id) {
                return;
            }
            rx::batch(|| {
                select_channel_messages(Some(guild_id), thread_id, message_id);
                tell_notifications(thread_id);
            });
        });
    }
}

rx::store!(pub fn navigation_side_effects() -> NavigationSideEffectsStore = NavigationSideEffectsStore::default(););
