// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagingMessages.ts

//! The windows of loaded messages of all channels, and what events do to them. They are not observable one by one:
//! who draws `get_messages(channel)` also reads `version()`, as in the source.
//!
//! Messages of the last visit are put in all at once: none are held back, no older ones put off. They stay on the
//! screen until the server's own page takes their place (`docs/CHOICES.md`).

mod changes;
mod commands;
mod loading;
#[cfg(test)]
mod tests;

use super::channel_messages::ChannelMessages;
use super::messaging_message::Message;
use crate::{channels, selected_channel};
use base::constants::channel_constants::message_states;
use base::Id;
use host::account_work;
use host::gateway::connection;
use rustc_hash::{FxHashMap, FxHashSet};
use rx::{untracked, Disposer, Obs};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use ui_base::state::dimension::{dimension, ChannelDimensions};

/// A jump that waits until its channel is shown or the connection is there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingJumpDispatch {
    pub message_id: Id,
    pub flash: Option<bool>,
    pub offset: Option<f64>,
    pub return_to_message_id: Option<Id>,
    pub return_channel_id: Option<Id>,
    pub return_guild_id: Option<Id>,
    pub jump_type: Option<&'static str>,
}

#[derive(Default)]
pub struct MessagingMessagesStore {
    pending_jump_dispatches: RefCell<FxHashMap<Id, PendingJumpDispatch>>,
    stale_window_refetched_at: RefCell<FxHashMap<Id, f64>>,
    update_counter: Obs<u32>,
    cache_generation: Obs<u32>,
    pending_full_hydration: Cell<bool>,
    /// Shows the last visit; the server has not been asked yet.
    seeded: RefCell<FxHashSet<Id>>,
}

impl MessagingMessagesStore {
    /// Another number after every change of any channel.
    pub fn version(&self) -> u32 {
        self.update_counter.get()
    }
    /// Another number when all was forgotten: an answer that was asked for before must not be put in.
    pub fn cache_generation(&self) -> u32 {
        self.cache_generation.get()
    }

    fn notify_change(&self) {
        self.update_counter.update(|counter| *counter = counter.wrapping_add(1));
    }

    fn commit_messages(&self, messages: Rc<ChannelMessages>) -> Rc<ChannelMessages> {
        ChannelMessages::commit(messages)
    }

    fn clear_messages(&self, channel_id: Id) {
        self.seeded.borrow_mut().remove(&channel_id);
        ChannelMessages::clear(channel_id);
    }

    fn forget_channel(&self, channel_id: Id) {
        self.clear_messages(channel_id);
        dimension().forget_channel(channel_id);
    }

    pub fn get_messages(&self, channel_id: Id) -> Rc<ChannelMessages> {
        ChannelMessages::get_or_create(channel_id)
    }

    pub fn get_cached_messages(&self, channel_id: Id) -> Option<Rc<ChannelMessages>> {
        ChannelMessages::get_cached(channel_id)
    }

    /// Only in the window that is shown.
    pub fn get_message(&self, channel_id: Id, message_id: Id) -> Option<Rc<Message>> {
        ChannelMessages::get_or_create(channel_id).get(message_id)
    }

    pub fn get_last_editable_message(&self, channel_id: Id) -> Option<Rc<Message>> {
        self.get_messages(channel_id).search_from_newest(|message| {
            message.is_current_user_author()
                && message.state == message_states::SENT
                && message.is_user_message()
                && message.message_snapshots.is_none()
                && message.poll.is_none()
        })
    }

    pub fn has_newest_messages(&self, channel_id: Id) -> bool {
        self.get_cached_messages(channel_id).is_some_and(|messages| messages.has_newest_messages())
    }

    fn has_loaded_page(&self, messages: &ChannelMessages) -> bool {
        messages.ready && messages.length() > 0 && !messages.cached
    }

    /// The server has newer messages than a window that was shown without the connection.
    fn is_cached_window_behind_channel(&self, channel_id: Id) -> bool {
        let Some(messages) = self.get_cached_messages(channel_id) else { return false };
        let newest_cached = messages.last().map(|message| message.id);
        let last_message = channels().get_channel(channel_id).and_then(|channel| channel.last_message_id);
        messages.cached
            && !messages.has_more_after
            && matches!((last_message, newest_cached), (Some(last), Some(newest)) if last > newest)
    }

    /// The newest messages of the channels of a community that is not looked at.
    pub fn handle_passive_last_message_updates(&self, channels: &BTreeMap<Id, Id>) {
        let mut changed = false;
        for (channel_id, last_message_id) in channels {
            let Some(messages) = self.get_cached_messages(*channel_id) else { continue };
            let Some(newest) = messages.last().filter(|_| !messages.cached && messages.has_newest_messages()) else { continue };
            if *last_message_id > newest.id {
                self.commit_messages(messages.with_patch(|patch| patch.cached = true));
                changed = true;
            }
        }
        if changed {
            self.notify_change();
        }
    }

    pub fn set_pending_jump_dispatch(&self, channel_id: Id, dispatch: PendingJumpDispatch) {
        self.pending_jump_dispatches.borrow_mut().insert(channel_id, dispatch);
    }

    fn take_pending_jump_dispatch(&self, channel_id: Id, message_id: Id) -> Option<PendingJumpDispatch> {
        let dispatch = self.pending_jump_dispatches.borrow_mut().remove(&channel_id);
        dispatch.filter(|dispatch| dispatch.message_id == message_id)
    }

    pub fn handle_session_invalidated(&self) -> bool {
        for messages in ChannelMessages::all() {
            self.forget_channel(messages.channel_id);
        }
        self.pending_jump_dispatches.take();
        self.stale_window_refetched_at.take();
        self.cache_generation.update(|generation| *generation = generation.wrapping_add(1));
        self.pending_full_hydration.set(true);
        self.notify_change();
        true
    }

    /// `ChannelMessages.retainChannel` and its opposite are called on [`ChannelMessages`] itself.
    pub fn forget_unfocused_visit_channel(&self, channel_id: Id) {
        if untracked(|| selected_channel().current_channel_id()) == Some(channel_id) {
            return;
        }
        self.clear_messages(channel_id);
        self.notify_change();
    }

    pub fn handle_guild_threads_purged(&self, guild_id: Id) {
        for ChannelMessages { channel_id, .. } in ChannelMessages::all().iter().map(|messages| &**messages) {
            if channels().get_channel(*channel_id).is_some_and(|channel| channel.guild_id == Some(guild_id)) {
                self.forget_channel(*channel_id);
            }
        }
    }

    /// Forgets the channels that are gone.
    pub fn handle_cleanup(&self) -> bool {
        for messages in ChannelMessages::all() {
            if channels().get_channel(messages.channel_id).is_none() {
                self.forget_channel(messages.channel_id);
            }
        }
        self.notify_change();
        false
    }

    /// Calls `callback` at once and after every change.
    pub fn subscribe(&'static self, callback: impl Fn() + 'static) -> Disposer {
        rx::autorun(move || {
            self.version();
            untracked(&callback);
        })
    }
}

rx::store!(pub fn messaging_messages() -> MessagingMessagesStore = MessagingMessagesStore::default(););

pub fn start() {
    let store = messaging_messages();
    crate::app::resettable_states::register("Messages", || {
        messaging_messages().handle_session_invalidated();
    });
    std::mem::forget(account_work::on_transition(|phase, _| {
        if phase == account_work::Phase::Released && untracked(|| connection().ready.get()) {
            store.handle_gateway_ready();
        }
    }));
}

fn record_scrolled_to_bottom(channel_id: Id) {
    dimension().record_channel(channel_id, ChannelDimensions { scroll_top: 1.0, scroll_height: 1.0, offset_height: 0.0 });
}
