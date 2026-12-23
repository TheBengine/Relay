// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/ReadStates.ts

#[path = "read_states/handlers.rs"]
mod handlers;
#[cfg(test)]
#[path = "read_states/tests.rs"]
mod tests;

use crate::read_state::read_state_ack_journal::record_read_state_ack;
use crate::read_state::read_state_ack_machine::{resolve_read_state_ack_decision, ReadStateAckDecision, ReadStateAckInput};
use crate::read_state::read_state_ack_queue::{FlushMode, ReadStateAckQueue};
use crate::read_state::read_state_entry::ReadStateEntry;
use crate::read_state::read_states_shared::*;
use crate::{channel_threads, channels, guilds, messaging_messages, notification_auto_ack};
use base::wire;
use base::Id;
use host::http::{self, Error};
use host::log::Logger;
use indexmap::{IndexMap, IndexSet};
use rx::Obs;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("ReadStates");

type Listener = Rc<dyn Fn()>;

#[derive(Default)]
pub struct ReadStatesStore {
    states: RefCell<IndexMap<Id, Rc<ReadStateEntry>>>,
    archived_states: RefCell<IndexMap<Id, ArchivedReadState>>,
    mention_channels: RefCell<IndexSet<Id>>,
    listeners: RefCell<Vec<(u32, Listener)>>,
    last_listener: Cell<u32>,
    version: Obs<u32>,
    private_channel_version: Obs<u32>,
    has_pending_private_channel_change: Cell<bool>,
    ack_queue: ReadStateAckQueue,
    /// By channel: its community, `None` for direct messages.
    pending_changes: RefCell<IndexMap<Id, Option<Id>>>,
    pending_global_recompute: Cell<bool>,
    suppress_version_bump_depth: Cell<u32>,
    has_suppressed_version_bump: Cell<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadStateChange {
    pub channel_id: Id,
    pub guild_id: Option<Id>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingChanges {
    pub all: bool,
    pub changes: Vec<ReadStateChange>,
}

/// Which read states of the source's `notifyChange` are concerned.
#[derive(Clone, Copy)]
enum Changed {
    Everything,
    Channel(Id),
    /// It is gone already; this was its community.
    Removed(Id, Option<Id>),
}

rx::store!(pub fn read_states() -> ReadStatesStore = ReadStatesStore::default(););

impl ReadStatesStore {
    /// Goes up with every change.
    pub fn version(&self) -> u32 {
        self.version.get()
    }

    pub fn private_channel_version(&self) -> u32 {
        self.private_channel_version.get()
    }

    fn note_private_channel_change(&self, guild_id: Option<Id>) {
        if guild_id.is_none() {
            self.has_pending_private_channel_change.set(true);
        }
    }

    fn bump_version(&self) {
        if self.suppress_version_bump_depth.get() > 0 {
            self.has_suppressed_version_bump.set(true);
        } else {
            self.flush_version_bump();
        }
    }

    fn flush_version_bump(&self) {
        let private = self.has_pending_private_channel_change.take();
        rx::batch(|| {
            self.version.set(self.version.get_untracked().wrapping_add(1));
            if private {
                self.private_channel_version.set(self.private_channel_version.get_untracked().wrapping_add(1));
            }
        });
        let listeners: Vec<Listener> = self.listeners.borrow().iter().map(|(_, listener)| listener.clone()).collect();
        for listener in listeners {
            listener();
        }
    }

    fn suppress_version_bumps(&self, callback: impl FnOnce()) {
        self.suppress_version_bump_depth.set(self.suppress_version_bump_depth.get() + 1);
        callback();
        self.suppress_version_bump_depth.set(self.suppress_version_bump_depth.get().saturating_sub(1));
        if self.suppress_version_bump_depth.get() == 0 && self.has_suppressed_version_bump.take() {
            self.flush_version_bump();
        }
    }

    fn refresh_mention_channel(&self, channel_id: Id) {
        let mentioned = self.get_if_exists(channel_id).is_some_and(|state| state.mention_count() > 0 && state.supports_mentions());
        let mut mention_channels = self.mention_channels.borrow_mut();
        if mentioned {
            mention_channels.insert(channel_id);
        } else {
            mention_channels.shift_remove(&channel_id);
        }
    }

    fn rebuild_mention_channels(&self) {
        self.mention_channels.take();
        for channel_id in self.get_channel_ids() {
            self.refresh_mention_channel(channel_id);
        }
    }

    /// A channel with more mentions than before goes to the end.
    fn set_mention_count(&self, state: &ReadStateEntry, mention_count: u32) {
        if mention_count > state.mention_count() {
            self.mention_channels.borrow_mut().shift_remove(&state.channel_id);
        }
        state.set_mention_count(mention_count);
        self.refresh_mention_channel(state.channel_id);
    }

    fn clear_unread_state_if_read(&self, state: &ReadStateEntry) {
        if !state.has_unread() {
            state.estimated.set(false);
            state.set_unread_count(0);
            state.set_oldest_unread_message_id(None);
        }
    }

    fn notify_change(&self, changed: Changed) {
        match changed {
            Changed::Everything => {
                self.rebuild_mention_channels();
                self.pending_global_recompute.set(true);
                self.pending_changes.take();
                self.note_private_channel_change(None);
            }
            Changed::Channel(channel_id) if !self.pending_global_recompute.get() => {
                self.refresh_mention_channel(channel_id);
                self.add_pending_change(channel_id);
            }
            Changed::Removed(channel_id, guild_id) if !self.pending_global_recompute.get() => {
                self.refresh_mention_channel(channel_id);
                self.note_private_channel_change(guild_id);
                self.pending_changes.borrow_mut().insert(channel_id, guild_id);
            }
            _ => (),
        }
        self.bump_version();
    }

    fn add_pending_change(&self, channel_id: Id) {
        if self.pending_global_recompute.get() {
            return;
        }
        let guild_id = self.get_if_exists(channel_id).and_then(|state| state.guild_id());
        self.note_private_channel_change(guild_id);
        self.pending_changes.borrow_mut().insert(channel_id, guild_id);
    }

    pub fn consume_pending_changes(&self) -> PendingChanges {
        let all = self.pending_global_recompute.take();
        let pending = self.pending_changes.take();
        let changes = pending.into_iter().filter(|_| !all).map(|(channel_id, guild_id)| ReadStateChange { channel_id, guild_id });
        PendingChanges { all, changes: changes.collect() }
    }

    /// Makes it when there is none.
    pub fn get(&self, channel_id: Id) -> Rc<ReadStateEntry> {
        self.states.borrow_mut().entry(channel_id).or_insert_with(|| Rc::new(ReadStateEntry::new(channel_id))).clone()
    }

    pub fn get_if_exists(&self, channel_id: Id) -> Option<Rc<ReadStateEntry>> {
        self.states.borrow().get(&channel_id).cloned()
    }

    fn all_states(&self) -> Vec<Rc<ReadStateEntry>> {
        self.states.borrow().values().cloned().collect()
    }

    pub fn clear(&'static self, channel_id: Id) -> bool {
        let Some(entry) = self.get_if_exists(channel_id) else { return false };
        let guild_id = entry.guild_id();
        self.ack_queue.cancel(channel_id);
        self.states.borrow_mut().shift_remove(&channel_id);
        self.mention_channels.borrow_mut().shift_remove(&channel_id);
        self.notify_change(Changed::Removed(channel_id, guild_id));
        true
    }

    pub fn clear_all(&self) {
        self.reset();
        self.notify_change(Changed::Everything);
    }

    fn reset(&self) {
        self.states.take();
        self.archived_states.take();
        self.mention_channels.take();
        self.pending_changes.take();
        self.pending_global_recompute.set(false);
        self.ack_queue.clear();
    }

    /// The one mentioned last at the end.
    pub fn mention_channel_ids(&self) -> Vec<Id> {
        let known: Vec<Id> = self.mention_channels.borrow().iter().copied().collect();
        let (ids, gone): (Vec<Id>, Vec<Id>) =
            known.into_iter().partition(|id| self.get_if_exists(*id).is_some_and(|state| state.supports_mentions()));
        self.mention_channels.borrow_mut().retain(|id| !gone.contains(id));
        ids
    }

    pub fn is_automatic_ack_enabled(&self, channel_id: Id) -> bool {
        notification_auto_ack().is_automatic_ack_enabled(channel_id)
    }

    fn unread_state(&self, channel_id: Id) -> Option<Rc<ReadStateEntry>> {
        self.get_if_exists(channel_id).filter(|state| state.has_unread())
    }

    fn mentioned_state(&self, channel_id: Id) -> Option<Rc<ReadStateEntry>> {
        self.get_if_exists(channel_id).filter(|state| state.supports_mentions())
    }

    pub fn get_unread_count(&self, channel_id: Id) -> u32 {
        self.version.get();
        self.unread_state(channel_id).map_or(0, |state| state.unread_count())
    }

    pub fn get_mention_count(&self, channel_id: Id) -> u32 {
        self.version.get();
        self.mentioned_state(channel_id).map_or(0, |state| state.mention_count())
    }

    pub fn get_manual_ack_mention_count(&self, channel_id: Id, message_id: Id) -> u32 {
        self.get_if_exists(channel_id).map_or(0, |state| state.compute_mention_count_after_ack(message_id))
    }

    pub fn has_unread(&self, channel_id: Id) -> bool {
        self.version.get();
        self.unread_state(channel_id).is_some()
    }

    pub fn has_unread_private_channel(&self, channel_id: Id) -> bool {
        self.private_channel_version.get();
        self.unread_state(channel_id).is_some()
    }

    pub fn get_private_channel_unread_count(&self, channel_id: Id) -> u32 {
        self.private_channel_version.get();
        self.unread_state(channel_id).map_or(0, |state| state.unread_count())
    }

    pub fn get_private_channel_mention_count(&self, channel_id: Id) -> u32 {
        self.private_channel_version.get();
        self.mentioned_state(channel_id).map_or(0, |state| state.mention_count())
    }

    pub fn is_unread_or_mentioned(&self, channel_id: Id) -> bool {
        self.version.get();
        self.get_if_exists(channel_id).is_some_and(|state| state.is_unread_or_mentioned())
    }

    pub fn ack_message_id(&self, channel_id: Id) -> Option<Id> {
        self.get_if_exists(channel_id).filter(|state| state.can_be_unread())?.ack_message_id()
    }

    pub fn last_message_id(&self, channel_id: Id) -> Option<Id> {
        self.get_if_exists(channel_id)?.last_message_id()
    }

    pub fn get_oldest_unread_message_id(&self, channel_id: Id) -> Option<Id> {
        self.get_if_exists(channel_id).filter(|state| state.supports_unread_tracking())?.oldest_unread_message_id()
    }

    pub fn get_oldest_unread_jump_target_id(&self, channel_id: Id) -> Option<Id> {
        let state = self.unread_state(channel_id)?;
        let Some(ack_message_id) = state.ack_message_id() else { return state.oldest_unread_message_id() };
        let messages = messaging_messages().get_messages(channel_id);
        let boundary_loaded =
            !messages.has_more_before || messages.buffered().any(|message| message.id <= ack_message_id);
        state.oldest_unread_message_id().filter(|_| boundary_loaded).or(Some(ack_message_id))
    }

    pub fn get_visual_unread_message_id(&self, channel_id: Id) -> Option<Id> {
        self.get_if_exists(channel_id).filter(|state| state.supports_unread_tracking())?.visual_unread_message_id()
    }

    pub fn get_channel_ids(&self) -> Vec<Id> {
        self.states.borrow().keys().copied().collect()
    }

    pub fn capture_mention_counts(&self) -> IndexMap<Id, u32> {
        let states = self.states.borrow();
        states.iter().filter(|(_, state)| state.mention_count() > 0).map(|(id, state)| (*id, state.mention_count())).collect()
    }

    pub fn clear_sticky_unread(&self, channel_id: Id) {
        if let Some(state) = self.get_if_exists(channel_id) {
            state.clear_sticky_unread();
            self.notify_change(Changed::Channel(channel_id));
        }
    }

    pub(crate) fn is_preview_channel(&self, channel_id: Id) -> bool {
        let guild_id = channels().get_channel(channel_id).and_then(|channel| channel.guild_id);
        guild_id.and_then(|id| guilds().get_guild(id)).is_some_and(|guild| guild.visiting)
    }

    pub fn has_unread_pins(&self, channel_id: Id) -> bool {
        self.version.get();
        self.get_if_exists(channel_id).is_some_and(|state| {
            state.can_be_unread() && state.last_pin_timestamp.get() > state.acknowledged_pin_timestamp.get()
        })
    }

    pub fn get_last_pin_timestamp(&self, channel_id: Id) -> f64 {
        self.version.get();
        self.get_if_exists(channel_id).map_or(0.0, |state| state.last_pin_timestamp.get())
    }

    /// Calls at once and then after every change, until the answer is dropped or for good with `forever()`.
    pub fn subscribe(&'static self, callback: impl Fn() + 'static) -> ReadStatesSubscription {
        let id = self.last_listener.get().wrapping_add(1);
        self.last_listener.set(id);
        let callback: Listener = Rc::new(callback);
        self.listeners.borrow_mut().push((id, callback.clone()));
        callback();
        ReadStatesSubscription(Some(id))
    }

    pub async fn flush_pending_acks(&'static self) {
        self.ack_queue.flush(FlushMode::All).await;
    }

    fn apply_ack(&self, state: &ReadStateEntry, options: AckOptions) -> Option<AppliedAck> {
        let decision = resolve_read_state_ack_decision(ReadStateAckInput {
            requested_message_id: options.message_id,
            last_message_id: state.last_message_id(),
            ack_message_id: state.ack_message_id(),
            acked_manually: state.acked_manually.get(),
            messages_loaded: state.messages_loaded.get(),
            supports_unread_tracking: state.supports_unread_tracking(),
            has_mentions: state.has_mentions(),
            has_oldest_unread_message: state.oldest_unread_message_id().is_some(),
            has_sticky_unread_message: state.sticky_unread_message_id().is_some(),
            local: options.local,
            force: options.force,
            is_explicit_user_action: options.is_explicit_user_action,
            preserve_sticky_unread: options.preserve_sticky_unread,
        });
        let ReadStateAckDecision::Ack { message_id, had_mentions, should_preserve_sticky_unread, should_clear_manual_ack } = decision
        else {
            return None;
        };
        if should_preserve_sticky_unread {
            state.set_sticky_unread_message_id(state.oldest_unread_message_id());
        }
        state.estimated.set(false);
        state.set_unread_count(0);
        self.set_mention_count(state, 0);
        state.set_ack_message_id(Some(message_id));
        record_read_state_ack(state.channel_id, Some(message_id), false);
        state.set_oldest_unread_message_id(None);
        if should_clear_manual_ack {
            state.acked_manually.set(false);
            state.clear_sticky_unread();
        }
        Some(AppliedAck { message_id, had_mentions })
    }

    fn apply_pin_ack(&self, state: &ReadStateEntry, ack_timestamp: f64) -> bool {
        let is_newer = ack_timestamp > state.acknowledged_pin_timestamp.get();
        if is_newer {
            state.acknowledged_pin_timestamp.set(ack_timestamp);
        }
        is_newer
    }

    fn queue_applied_ack(&'static self, channel_id: Id, result: AppliedAck, immediate: bool) {
        self.ack_queue.enqueue(channel_id, result.message_id, immediate, result.had_mentions);
        self.ack_forum_of_newest_post(channel_id, immediate);
    }

    /// Reading the only new post of a forum reads the forum.
    fn ack_forum_of_newest_post(&'static self, post_id: Id, immediate: bool) {
        let forum_id = channels().get_channel(post_id).and_then(|post| post.parent_id);
        let Some(forum) = forum_id.and_then(|id| channels().get_channel(id)).filter(|forum| forum.is_thread_only()) else {
            return;
        };
        if self.last_message_id(forum.id) != Some(post_id) || !self.has_unread(forum.id) {
            return;
        }
        let forum_ack_id = self.ack_message_id(forum.id);
        let posts = channel_threads().get_thread_ids_for_parent(forum.id);
        if posts.iter().any(|id| *id != post_id && Some(*id) > forum_ack_id) {
            return;
        }
        self.handle_channel_ack(forum.id, Some(post_id), immediate, false);
    }

    pub(crate) async fn post_ack_entries(&self, entries: &[ReadStateAckRequestEntry]) -> Result<ReadStateAckResponse, Error> {
        http::post(crate::app::endpoints::READ_STATES_ACK).json(&serde_json::json!({"read_states": entries})).send().await
    }

    pub(crate) fn apply_ack_response(&'static self, response: &ReadStateAckResponse, manual: bool) {
        rx::batch(|| {
            for read_state in &response.read_states {
                let Some(message_id) = read_state.last_message_id.cloned() else { continue };
                let mention_count = Some(read_state.mention_count.or(0));
                self.apply_message_ack(read_state.id, message_id, mention_count, manual, read_state.version.cloned());
            }
        });
    }

    pub async fn send_manual_ack(&'static self, channel_id: Id, message_id: Id, mention_count: u32) -> Result<(), Error> {
        if self.is_preview_channel(channel_id) {
            return Ok(());
        }
        let entry = ReadStateAckRequestEntry { channel_id, message_id, mention_count: Some(mention_count), manual: Some(true) };
        let response = self.post_ack_entries(&[entry]).await?;
        self.apply_ack_response(&response, true);
        Ok(())
    }
}

/// Of [`ReadStatesStore::subscribe`]; ends when it is dropped.
#[must_use = "it ends when it is dropped"]
pub struct ReadStatesSubscription(Option<u32>);

impl ReadStatesSubscription {
    pub fn forever(mut self) {
        self.0 = None;
    }
}

impl Drop for ReadStatesSubscription {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            read_states().listeners.borrow_mut().retain(|(known, _)| *known != id);
        }
    }
}
