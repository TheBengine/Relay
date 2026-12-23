// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/ReadStates.ts

//! What the server, the loaded messages and the person do to the read states.

use super::*;
use crate::channel::dimension::dimension;
use crate::read_state::quiet_stage_message::is_quiet_stage_message;
use crate::read_state::read_state_ack_journal::journaled_ack_newer_than;
use crate::read_state::read_state_incoming_message_machine::{
    resolve_read_state_incoming_message_decision, ReadStateIncomingMessageDecision, ReadStateIncomingMessageInput,
};
use crate::read_state::read_state_server_ack_machine::{
    resolve_read_state_server_ack_decision, ReadStateServerAckDecision, ReadStateServerAckInput,
};
use crate::{initialization, relationships, users};
use base::constants::channel_constants::{
    channel_types, message_types, GUILD_TEXT_BASED_CHANNEL_TYPES, TEXT_BASED_CHANNEL_TYPES,
};
use base::constants::thread_constants::{THREAD_FEATURE_CHANNEL_TYPES, THREAD_ONLY_CHANNEL_TYPES};
use base::Str;
use host::gateway::event;
use std::collections::{BTreeMap, HashSet};

fn is_text_or_thread(kind: u32) -> bool {
    TEXT_BASED_CHANNEL_TYPES.contains(&kind) || THREAD_FEATURE_CHANNEL_TYPES.contains(&kind)
}

impl ReadStatesStore {
    pub fn ack_pins(&'static self, channel_id: Id) {
        if initialization().is_stale() {
            return;
        }
        let state = self.get(channel_id);
        let previous_ack = state.acknowledged_pin_timestamp.get();
        if !self.apply_pin_ack(&state, state.last_pin_timestamp.get()) {
            return;
        }
        let optimistic_ack = state.acknowledged_pin_timestamp.get();
        self.notify_change(Changed::Channel(channel_id));
        in_background(async move {
            let Err(error) = http::post(crate::app::endpoints::channel_pins_ack(channel_id)).done().await else { return };
            LOGGER.error(format!("Failed to ack pins for {channel_id}: {error:?}"));
            let is_same = self.get_if_exists(channel_id).is_some_and(|now| Rc::ptr_eq(&now, &state));
            if is_same && state.acknowledged_pin_timestamp.get() == optimistic_ack {
                state.acknowledged_pin_timestamp.set(previous_ack);
                self.notify_change(Changed::Channel(channel_id));
            }
        });
    }

    pub fn handle_gateway_ready(&'static self, read_state: &[wire::ReadState], channels: &[&wire::Channel]) {
        self.suppress_version_bumps(|| {
            let preserved_acks = self.ack_queue.capture();
            let is_stale = initialization().is_stale();
            // The messages on the screen stay while it connects again, and so does the line above the new ones.
            let restored: Vec<(Id, Option<BootStateUnreadBoundary>)> = (self.all_states().iter())
                .filter(|state| is_stale && state.messages_loaded.get())
                .map(|state| (state.channel_id, self.capture_unread_boundary(state.channel_id)))
                .collect();
            self.reset();
            let mut channels_with_read_state = HashSet::new();
            for sent in read_state {
                channels_with_read_state.insert(sent.id);
                let state = self.get(sent.id);
                self.set_mention_count(&state, sent.mention_count.or(0));
                state.set_ack_message_id(sent.last_message_id.cloned());
                state.acknowledged_pin_timestamp.set(parse_timestamp(sent.last_pin_timestamp.value()));
                state.server_version.replace(sent.version.cloned());
            }
            for channel in channels {
                if !is_text_or_thread(channel.r#type.or(0)) {
                    continue;
                }
                let state = self.get(channel.id);
                state.set_last_message_id(channel.last_message_id.cloned());
                state.last_pin_timestamp.set(parse_timestamp(channel.last_pin_timestamp.value()));
                state.stored_guild_id.set(channel.guild_id.cloned());
                if !channels_with_read_state.contains(&channel.id) {
                    self.set_mention_count(&state, 0);
                }
                self.clear_unread_state_if_read(&state);
            }
            for (channel_id, boundary) in restored {
                self.apply_loaded_messages(channel_id, None);
                self.restore_unread_boundary(channel_id, boundary);
            }
            self.ack_queue.restore(&preserved_acks);
            self.notify_change(Changed::Everything);
        });
    }

    pub fn hydrate_from_snapshot(&'static self, read_states: &[(Id, SnapshotReadStateRow)]) {
        self.suppress_version_bumps(|| {
            let preserved_acks = self.ack_queue.capture();
            self.reset();
            for (channel_id, row) in read_states {
                self.hydrate_snapshot_entry(*channel_id, row);
            }
            self.ack_queue.restore(&preserved_acks);
            self.notify_change(Changed::Everything);
        });
    }

    pub fn hydrate_snapshot_entry(&self, channel_id: Id, row: &SnapshotReadStateRow) {
        let state = self.get(channel_id);
        let journaled = journaled_ack_newer_than(channel_id, row.ack_message_id);
        let covers_last_message = journaled.is_some_and(|journaled| row.last_message_id <= journaled.ack);
        self.set_mention_count(&state, if covers_last_message { 0 } else { row.mention_count });
        state.set_ack_message_id(journaled.and_then(|journaled| journaled.ack).or(row.ack_message_id));
        state.acknowledged_pin_timestamp.set(row.ack_pin_timestamp);
        state.server_version.replace(row.server_version.clone());
        state.set_last_message_id(row.last_message_id);
        state.stored_guild_id.set(row.guild_id);
        let channel = channels().get_channel(channel_id);
        state.last_pin_timestamp.set(channel.and_then(|channel| channel.last_pin_timestamp).unwrap_or(0.0));
        self.clear_unread_state_if_read(&state);
        self.notify_change(Changed::Channel(channel_id));
    }

    pub fn handle_guild_create(&self, guild: &wire::GuildReady) {
        self.suppress_version_bumps(|| {
            for channel in guild.channels.value().into_iter().flatten() {
                let kind = channel.r#type.or(0);
                if GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&kind) || THREAD_ONLY_CHANNEL_TYPES.contains(&kind) {
                    self.seed_guild_channel(guild.id, channel);
                }
            }
            for thread in guild.threads.value().into_iter().flatten() {
                self.seed_guild_channel(guild.id, thread);
            }
            self.notify_change(Changed::Everything);
        });
    }

    fn seed_guild_channel(&self, guild_id: Id, channel: &wire::Channel) {
        let state = self.get(channel.id);
        state.set_last_message_id(channel.last_message_id.cloned());
        state.last_pin_timestamp.set(parse_timestamp(channel.last_pin_timestamp.value()));
        state.stored_guild_id.set(Some(guild_id));
        self.clear_unread_state_if_read(&state);
        self.refresh_mention_channel(channel.id);
    }

    pub fn handle_load_messages(&self, channel_id: Id, is_after: bool, messages: &[wire::Message]) {
        let boundary = is_reconciling_seeded_window(channel_id).then(|| self.capture_unread_boundary(channel_id)).flatten();
        self.apply_loaded_messages(channel_id, is_after.then_some(messages.len() as u32));
        self.restore_unread_boundary(channel_id, boundary);
        self.notify_change(Changed::Channel(channel_id));
    }

    pub fn capture_unread_boundary(&self, channel_id: Id) -> Option<BootStateUnreadBoundary> {
        let state = self.get_if_exists(channel_id)?;
        Some(BootStateUnreadBoundary {
            ack_message_id: state.ack_message_id(),
            oldest_unread_message_id: state.oldest_unread_message_id(),
            visual_unread_message_id: state.visual_unread_message_id(),
        })
    }

    pub fn restore_unread_boundary(&self, channel_id: Id, boundary: Option<BootStateUnreadBoundary>) {
        let (Some(boundary), Some(state)) = (boundary, self.get_if_exists(channel_id)) else { return };
        if state.ack_message_id() != boundary.ack_message_id {
            return;
        }
        if boundary.oldest_unread_message_id.is_some() {
            state.set_oldest_unread_message_id(boundary.oldest_unread_message_id);
        }
        if boundary.visual_unread_message_id.is_some() {
            state.set_sticky_unread_message_id(boundary.visual_unread_message_id);
        }
        self.notify_change(Changed::Channel(channel_id));
    }

    pub fn handle_restored_messages(&self, channel_ids: &[Id]) {
        for channel_id in channel_ids {
            self.apply_loaded_messages(*channel_id, None);
        }
        self.notify_change(Changed::Everything);
    }

    pub fn restore_unread_views(&self, views: &[(Id, BootStateUnreadView)]) {
        for (channel_id, view) in views {
            let state = self.get(*channel_id);
            if state.ack_message_id() != view.ack_message_id {
                continue;
            }
            if Some(view.last_message_id) > state.last_message_id() {
                state.set_last_message_id(Some(view.last_message_id));
            }
            state.set_unread_count(view.unread_count);
            state.estimated.set(view.estimated);
            state.set_oldest_unread_message_id(view.oldest_unread_message_id);
        }
        self.notify_change(Changed::Everything);
    }

    fn apply_loaded_messages(&self, channel_id: Id, appended_after_count: Option<u32>) {
        let state = self.get(channel_id);
        state.messages_loaded.set(true);
        let messages = get_messages(channel_id);
        let newest = messages.list.last().map(|message| message.id);
        if newest > state.last_message_id() {
            state.set_last_message_id(newest);
        }
        let ack = state.ack_message_id();
        let landed_on_ack = ack.is_some() && messages.jump_destination_id == ack;
        if state.has_unread() || messages.has_newest_messages || landed_on_ack {
            state.rebuild(None, false);
            self.clear_unread_state_if_read(&state);
        } else if let Some(count) = appended_after_count {
            if ack.is_some_and(|ack| messages.buffered.iter().any(|message| message.id == ack)) {
                state.set_unread_count(state.unread_count() + count);
                if state.oldest_unread_message_id().is_none() {
                    state.rebuild(None, false);
                }
            }
        }
    }

    pub fn handle_incoming_message(&'static self, channel_id: Id, message: &wire::Message) {
        let state = self.get(channel_id);
        let id = message.id;
        if let Some(guild_id) = message.guild_id.cloned() {
            state.stored_guild_id.set(Some(guild_id));
        }
        let last = state.last_message_id();
        let reopened_private_channel = state.is_private() && !state.messages_loaded.get() && last == Some(id);
        let covered_by_last_message = !reopened_private_channel && last >= Some(id);
        let current_user = users().get_current_user().map(|user| user.id);
        let author = message.author.value().map(|author| author.id);
        let had_unread_or_mentions = state.is_unread_or_mentioned();
        if Some(id) > last {
            state.set_last_message_id(Some(id));
        }
        let ack_locally = AckOptions { message_id: Some(id), local: true, ..AckOptions::default() };
        let kind = message.r#type.or(0);
        if is_quiet_stage_message(kind, message.mention_everyone.or(false)) {
            if !had_unread_or_mentions && state.ack_message_id().is_some() {
                self.ack_later(&state, ack_locally);
            }
            self.notify_change(Changed::Channel(channel_id));
            return;
        }
        let decision = resolve_read_state_incoming_message_decision(ReadStateIncomingMessageInput {
            is_current_user_author: current_user.is_some() && author == current_user && kind != message_types::POLL_RESULT,
            automatic_ack_enabled: self.is_automatic_ack_enabled(channel_id),
            is_at_bottom: dimension().channel_pinned_to_end(channel_id),
            author_blocked: author.is_some_and(|id| relationships().is_blocked(id)),
            had_unread_or_mentions,
            message_id: id,
            ack_message_id: state.ack_message_id(),
            covered_by_last_message,
        });
        match decision {
            ReadStateIncomingMessageDecision::AckCurrentUserMessage => {
                self.ack_queue.cancel(channel_id);
                state.clear_sticky_unread();
                self.apply_ack(&state, ack_locally);
            }
            ReadStateIncomingMessageDecision::AckAutomaticMessage => self.ack_later(
                &state,
                AckOptions { message_id: Some(id), preserve_sticky_unread: true, ..AckOptions::default() },
            ),
            ReadStateIncomingMessageDecision::AckBlockedMessage => self.ack_later(&state, ack_locally),
            ReadStateIncomingMessageDecision::IgnoreBlockedMessage | ReadStateIncomingMessageDecision::CoveredByAck => (),
            ReadStateIncomingMessageDecision::RecordUnread { covered_by_last_message } => {
                if state.oldest_unread_message_id().is_none() || state.oldest_unread_needs_recompute.get() {
                    state.set_oldest_unread_message_id(Some(id));
                }
                if !covered_by_last_message {
                    state.set_unread_count(state.unread_count() + 1);
                }
                if current_user.is_some_and(|me| state.should_mention_for(message, me, state.is_private())) {
                    self.set_mention_count(&state, state.mention_count() + 1);
                }
            }
        }
        self.notify_change(Changed::Channel(channel_id));
    }

    fn ack_later(&'static self, state: &ReadStateEntry, options: AckOptions) {
        if let Some(result) = self.apply_ack(state, options) {
            self.queue_applied_ack(state.channel_id, result, false);
        }
    }

    pub fn handle_message_delete(&self, channel_id: Id) {
        if let Some(state) = self.get_if_exists(channel_id) {
            state.rebuild(None, false);
        }
        self.notify_change(Changed::Channel(channel_id));
    }

    pub fn handle_forum_post_discarded(&self, channel_id: Id, last_message_id: Option<Id>) {
        let Some(state) = self.get_if_exists(channel_id) else { return };
        state.set_last_message_id(last_message_id);
        self.clear_unread_state_if_read(&state);
        self.notify_change(Changed::Channel(channel_id));
    }

    pub fn handle_channel_create(&self, channel: &wire::Channel) {
        let kind = channel.r#type.or(0);
        if !is_text_or_thread(kind) {
            return;
        }
        let state = self.get(channel.id);
        let last_message_id = channel.last_message_id.cloned();
        if THREAD_FEATURE_CHANNEL_TYPES.contains(&kind) && last_message_id <= state.last_message_id() {
            state.stored_guild_id.set(channel.guild_id.cloned().or(state.stored_guild_id.get()));
            self.notify_change(Changed::Channel(channel.id));
            return;
        }
        state.set_last_message_id(last_message_id);
        state.last_pin_timestamp.set(parse_timestamp(channel.last_pin_timestamp.value()));
        state.stored_guild_id.set(channel.guild_id.cloned());
        let archived = self.archived_states.borrow_mut().shift_remove(&channel.id);
        if let Some(archived) = archived {
            state.set_ack_message_id(archived.ack_message_id);
            state.acknowledged_pin_timestamp.set(archived.acknowledged_pin_timestamp);
        }
        self.notify_change(Changed::Channel(channel.id));
    }

    pub fn handle_passive_last_message_updates(&self, sent: &BTreeMap<Id, Id>, guild_id: Option<Id>) {
        let mut changed_channels = Vec::new();
        for (channel_id, last_message_id) in sent {
            let (Some(channel), Some(state)) = (channels().get_channel(*channel_id), self.get_if_exists(*channel_id)) else {
                continue;
            };
            if guild_id.is_some() && (channel.guild_id != guild_id || !is_text_or_thread(channel.kind)) {
                continue;
            }
            let mut changed = false;
            if guild_id.is_some() {
                changed = state.guild_id() != guild_id;
                state.stored_guild_id.set(guild_id);
            }
            if Some(*last_message_id) > state.last_message_id() {
                state.set_last_message_id(Some(*last_message_id));
                changed = true;
                self.clear_unread_state_if_read(&state);
            }
            if changed {
                changed_channels.push(*channel_id);
            }
        }
        if changed_channels.is_empty() {
            return;
        }
        for channel_id in changed_channels {
            self.add_pending_change(channel_id);
        }
        self.bump_version();
    }

    pub fn handle_channel_delete(&'static self, channel: &wire::Channel) {
        let kind = channel.r#type.cloned();
        let private = matches!(kind, Some(channel_types::DM | channel_types::GROUP_DM | channel_types::DM_PERSONAL_NOTES));
        let state = self.get_if_exists(channel.id);
        if let Some(state) = state.as_ref().filter(|_| private) {
            if kind == Some(channel_types::GROUP_DM) {
                self.ack_queue.cancel(channel.id);
            }
            state.messages_loaded.set(false);
            state.acked_manually.set(false);
            state.clear_sticky_unread();
            state.estimated.set(false);
            state.set_unread_count(0);
            state.set_oldest_unread_message_id(None);
            self.notify_change(Changed::Channel(channel.id));
            return;
        }
        let kept = kind
            .is_some_and(|kind| GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&kind) || THREAD_FEATURE_CHANNEL_TYPES.contains(&kind));
        if let Some(state) = state.filter(|_| channel.guild_id.value().is_some() && kept) {
            let archived = ArchivedReadState {
                ack_message_id: state.ack_message_id(),
                acknowledged_pin_timestamp: state.acknowledged_pin_timestamp.get(),
            };
            self.archived_states.borrow_mut().insert(channel.id, archived);
        }
        self.clear(channel.id);
    }

    pub fn handle_channel_ack(&'static self, channel_id: Id, message_id: Option<Id>, immediate: bool, force: bool) {
        if initialization().is_stale() {
            return;
        }
        let options = AckOptions { message_id, force, is_explicit_user_action: true, ..AckOptions::default() };
        if let Some(result) = self.apply_ack(&self.get(channel_id), options) {
            self.queue_applied_ack(channel_id, result, immediate || force);
            self.notify_change(Changed::Channel(channel_id));
        }
    }

    /// `entries`: a channel and the message up to which it is read.
    pub fn handle_bulk_channel_ack(&'static self, entries: &[(Id, Id)]) {
        if entries.is_empty() || initialization().is_stale() {
            return;
        }
        let mut changed_channels = Vec::new();
        for (channel_id, message_id) in entries {
            let options =
                AckOptions { message_id: Some(*message_id), force: true, is_explicit_user_action: true, ..AckOptions::default() };
            if let Some(result) = self.apply_ack(&self.get(*channel_id), options) {
                self.queue_applied_ack(*channel_id, result, true);
                changed_channels.push(*channel_id);
            }
        }
        if changed_channels.is_empty() {
            return;
        }
        for channel_id in changed_channels {
            self.refresh_mention_channel(channel_id);
            self.add_pending_change(channel_id);
        }
        self.bump_version();
    }

    pub fn handle_channel_ack_with_sticky_unread(&'static self, channel_id: Id) {
        if initialization().is_stale() {
            return;
        }
        let state = self.get(channel_id);
        if state.last_message_id().is_none() || (state.unread_count() == 0 && !state.is_ack_behind()) {
            return;
        }
        let options =
            AckOptions { message_id: state.last_message_id(), preserve_sticky_unread: true, ..AckOptions::default() };
        if let Some(result) = self.apply_ack(&state, options) {
            self.queue_applied_ack(channel_id, result, false);
            self.notify_change(Changed::Channel(channel_id));
        }
    }

    /// Without a time: up to the newest.
    pub fn handle_channel_pins_ack(&self, channel_id: Id, timestamp: Option<f64>) {
        let state = self.get(channel_id);
        if self.apply_pin_ack(&state, timestamp.unwrap_or(state.last_pin_timestamp.get())) {
            self.notify_change(Changed::Channel(channel_id));
        }
    }

    pub fn handle_channel_pins_update(&self, channel_id: Id, last_pin_timestamp: f64) {
        let state = self.get(channel_id);
        if state.last_pin_timestamp.get() != last_pin_timestamp {
            state.last_pin_timestamp.set(last_pin_timestamp);
            self.notify_change(Changed::Channel(channel_id));
        }
    }

    pub fn handle_message_ack(&'static self, event: &event::MessageAck) {
        let version = event.version.cloned();
        self.apply_message_ack(event.channel_id, event.message_id, Some(event.mention_count), event.manual, version);
    }

    pub(super) fn apply_message_ack(
        &'static self,
        channel_id: Id,
        message_id: Id,
        mention_count: Option<u32>,
        manual: bool,
        version: Option<Str>,
    ) {
        let state = self.get(channel_id);
        let server_version = state.server_version.borrow().clone();
        let decision = resolve_read_state_server_ack_decision(ReadStateServerAckInput {
            message_id,
            ack_message_id: state.ack_message_id(),
            version: version.as_deref(),
            server_version: server_version.as_deref(),
            manual,
            read_state_was_known: state.ack_message_id().is_some(),
            has_mention_count: mention_count.is_some(),
        });
        let take_version = || {
            if version.is_some() {
                state.server_version.replace(version.clone());
            }
        };
        let take_mention_count = || {
            if let Some(count) = mention_count {
                self.set_mention_count(&state, count);
            }
        };
        match decision {
            ReadStateServerAckDecision::IgnoreStaleVersion => (),
            ReadStateServerAckDecision::ApplyManualAck => {
                state.clear_sticky_unread();
                state.acked_manually.set(true);
                state.rebuild(Some(message_id), true);
                record_read_state_ack(channel_id, Some(message_id), true);
                take_version();
                self.ack_queue.cancel(channel_id);
                notification_auto_ack().disable_for_channel(channel_id);
                take_mention_count();
                self.notify_change(Changed::Channel(channel_id));
            }
            ReadStateServerAckDecision::IgnoreOlderMessage => take_version(),
            ReadStateServerAckDecision::RefreshCurrentAck { should_refresh_unread_estimate, should_notify, .. } => {
                take_version();
                take_mention_count();
                if should_refresh_unread_estimate {
                    self.clear_unread_state_if_read(&state);
                }
                if should_notify {
                    self.notify_change(Changed::Channel(channel_id));
                }
                self.ack_queue.cancel_if_covered(channel_id, message_id);
            }
            ReadStateServerAckDecision::AdvanceAck { .. } => {
                let options = AckOptions { message_id: Some(message_id), local: true, ..AckOptions::default() };
                if self.apply_ack(&state, options).is_none() {
                    return;
                }
                take_mention_count();
                take_version();
                self.ack_queue.cancel_if_covered(channel_id, message_id);
                self.notify_change(Changed::Channel(channel_id));
            }
        }
    }

    pub fn handle_clear_manual_ack(&self, channel_id: Id) {
        if self.get(channel_id).acked_manually.take() {
            self.notify_change(Changed::Channel(channel_id));
        }
    }

    pub fn handle_relationship_update(&self) {
        for state in self.all_states() {
            if state.messages_loaded.get() && state.is_unread_or_mentioned() {
                state.rebuild(None, true);
            }
        }
        self.notify_change(Changed::Everything);
    }
}
