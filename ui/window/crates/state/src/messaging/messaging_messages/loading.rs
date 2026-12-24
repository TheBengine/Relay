// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagingMessages.ts (asking for messages and putting in what came)

use super::{commands, dimension, record_scrolled_to_bottom, MessagingMessagesStore, PendingJumpDispatch};
use crate::messaging::channel_messages::{ChannelMessages, JumpOptions, LoadCompleteOptions};
use crate::{channels, guilds, selected_channel, selected_guild};
use base::constants::jump_constants::jump_types;
use base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
use base::{wire, Id};
use host::account_work;
use host::gateway::connection;

const STALE_WINDOW_REFETCH_INTERVAL_MS: f64 = 10_000.0;

impl MessagingMessagesStore {
    /// Shows messages of the last visit until the server gives its own.
    pub fn seed_from_boot_state(&self, channel_id: Id, page: &LoadCompleteOptions) {
        let loaded = ChannelMessages::get_or_create(channel_id).apply_loaded_window(page);
        self.commit_messages(loaded);
        self.seeded.borrow_mut().insert(channel_id);
        self.notify_change();
    }

    pub fn is_seeded(&self, channel_id: Id) -> bool {
        self.seeded.borrow().contains(&channel_id)
    }

    /// `refetchSeededWindow`: what is shown stays until the answer is there. A window that does not reach the newest
    /// message is asked for around the one that was read.
    fn refetch_seeded_window(&self, channel_id: Id) -> bool {
        if !self.seeded.borrow_mut().remove(&channel_id) {
            return false;
        }
        let Some(messages) = self.get_cached_messages(channel_id).filter(|messages| messages.length() > 0) else { return false };
        self.commit_messages(messages.with_patch(|patch| patch.cached = true));
        if !messages.has_more_after {
            commands::fetch_messages(channel_id, MAX_MESSAGES_PER_CHANNEL, None, false);
        }
        true
    }

    pub fn should_preload_latest_page(&self, channel_id: Id) -> bool {
        if !connection().connected.get() || channels().get_channel(channel_id).is_none() {
            return false;
        }
        let Some(messages) = self.get_cached_messages(channel_id) else { return true };
        if messages.loading_more || ChannelMessages::is_retained(channel_id) {
            return false;
        }
        if messages.length() == 0 {
            !messages.ready
        } else {
            messages.cached
        }
    }

    pub fn preload_latest_page(&self, channel_id: Id, guild_id: Option<Id>) -> bool {
        if !self.should_preload_latest_page(channel_id) {
            return false;
        }
        let channel = channels().get_channel(channel_id);
        let guild_id = guild_id.or_else(|| {
            let channel = channel?;
            channel.guild_id.or_else(|| channel.is_private().then_some(Id::ME))
        });
        self.handle_channel_select(guild_id, Some(channel_id), None);
        true
    }

    /// The connection is there, for the first time or again.
    pub fn handle_gateway_ready(&self) -> bool {
        if account_work::is_suspended() {
            return false;
        }
        let selected = selected_channel().current_channel_id();
        if let Some(channel_id) = selected {
            let pending = self.pending_jump_dispatches.borrow_mut().remove(&channel_id);
            if let Some(pending) = pending {
                commands::jump_to_message(channel_id, pending);
                self.pending_full_hydration.set(false);
                return true;
            }
        }
        let full = self.pending_full_hydration.get();
        let mut did_hydrate_selected = false;
        for messages in ChannelMessages::all() {
            let channel_id = messages.channel_id;
            if self.is_seeded(channel_id) && !full {
                if selected == Some(channel_id) && channels().get_channel(channel_id).is_some() {
                    did_hydrate_selected = self.refetch_seeded_window(channel_id);
                }
            } else if selected == Some(channel_id) && channels().get_channel(channel_id).is_some() {
                self.start_channel_hydration(channel_id, full);
                did_hydrate_selected = true;
            } else {
                // Loaded anew when it is opened.
                self.commit_messages(messages.with_patch(|patch| {
                    patch.ready = false;
                    patch.loading_more = false;
                }));
            }
        }
        if let Some(channel_id) = selected.filter(|_| full && !did_hydrate_selected) {
            self.start_channel_hydration(channel_id, true);
            did_hydrate_selected = true;
        }
        self.pending_full_hydration.set(false);
        if let Some(channel_id) = selected.filter(|id| !did_hydrate_selected && channels().get_channel(*id).is_some()) {
            did_hydrate_selected = self.fetch_first_page(channel_id);
        }
        self.notify_change();
        did_hydrate_selected
    }

    /// Unless something is there or on its way.
    fn fetch_first_page(&self, channel_id: Id) -> bool {
        let messages = ChannelMessages::get_or_create(channel_id);
        if messages.ready || messages.loading_more || messages.length() > 0 {
            return false;
        }
        self.commit_messages(messages.with_patch(|patch| patch.loading_more = true));
        commands::fetch_messages(channel_id, MAX_MESSAGES_PER_CHANNEL, None, false);
        true
    }

    fn start_channel_hydration(&self, channel_id: Id, force_scroll_to_bottom: bool) {
        if channels().get_channel(channel_id).is_none() {
            return;
        }
        let messages = ChannelMessages::get_or_create(channel_id);
        self.commit_messages(messages.with_patch(|patch| {
            patch.loading_more = true;
            patch.ready = false;
            patch.error = false;
        }));
        if force_scroll_to_bottom {
            record_scrolled_to_bottom(channel_id);
        }
        commands::fetch_messages(channel_id, MAX_MESSAGES_PER_CHANNEL, None, false);
    }

    /// True only when the jump has to wait for the connection.
    pub fn handle_channel_select(&self, guild_id: Option<Id>, channel_id: Option<Id>, message_id: Option<Id>) -> bool {
        let Some(channel_id) = channel_id.or(guild_id).filter(|id| *id != Id::ME) else { return false };
        let channel = channels().get_channel(channel_id);
        let is_connected = connection().connected.get();
        if is_connected && self.is_cached_window_behind_channel(channel_id) {
            self.clear_messages(channel_id);
        }
        let messages = ChannelMessages::get_or_create(channel_id);
        if let Some(message_id) = message_id {
            let stashed = self.take_pending_jump_dispatch(channel_id, message_id);
            let dispatch = stashed.unwrap_or_else(|| PendingJumpDispatch {
                message_id,
                flash: Some(true),
                jump_type: Some(jump_types::INSTANT),
                ..Default::default()
            });
            if !is_connected {
                self.set_pending_jump_dispatch(channel_id, dispatch);
                return true;
            }
            self.commit_messages(messages.with_patch(|patch| patch.loading_more = true));
            commands::jump_to_message(channel_id, dispatch);
            return false;
        }
        let has_loaded_page = self.has_loaded_page(&messages);
        if !is_connected || messages.loading_more || has_loaded_page {
            if has_loaded_page && dimension().channel_pinned_to_end(channel_id) {
                self.commit_messages(messages.trim_oldest(MAX_MESSAGES_PER_CHANNEL as usize));
                self.notify_change();
            }
            return false;
        }
        let is_private = channel.as_ref().is_some_and(|channel| channel.is_private());
        if let Some(guild_id) = guild_id.filter(|id| *id != Id::ME && !is_private) {
            let guild_id = if guild_id == Id::FAVORITES { channel.and_then(|channel| channel.guild_id) } else { Some(guild_id) };
            if guild_id.and_then(|id| guilds().get_guild(id)).is_none() {
                return false;
            }
        }
        self.commit_messages(messages.with_patch(|patch| patch.loading_more = true));
        self.notify_change();
        commands::fetch_messages(channel_id, MAX_MESSAGES_PER_CHANNEL, None, false);
        false
    }

    pub fn handle_guild_unavailable(&self, guild_id: Id, unavailable: bool) -> bool {
        if !unavailable {
            return false;
        }
        let selected = selected_channel().current_channel_id();
        let mut did_update = false;
        for messages in ChannelMessages::all() {
            let channel_id = messages.channel_id;
            if channels().get_channel(channel_id).is_some_and(|channel| channel.guild_id == Some(guild_id)) {
                self.forget_channel(channel_id);
                did_update = true;
                if selected == Some(channel_id) {
                    self.pending_full_hydration.set(true);
                }
            }
        }
        if did_update {
            self.notify_change();
        }
        did_update
    }

    pub fn handle_guild_create(&self, guild: &wire::GuildReady) -> bool {
        if selected_guild().selected_guild_id() != Some(guild.id) {
            return false;
        }
        let Some(channel_id) = selected_channel().selected_channel_ids().get(&guild.id) else { return false };
        let before = self.get_cached_messages(channel_id);
        let did_select = self.handle_channel_select(Some(guild.id), Some(channel_id), None);
        let Some(before) = before.filter(|before| !did_select && before.length() == 0) else { return did_select };
        if before.ready || before.loading_more {
            return did_select;
        }
        self.commit_messages(before.with_patch(|patch| patch.loading_more = true));
        commands::fetch_messages(channel_id, MAX_MESSAGES_PER_CHANNEL, None, false);
        self.notify_change();
        true
    }

    pub fn handle_load_messages(&self, channel_id: Id, jump: Option<&JumpOptions>) -> bool {
        self.commit_messages(ChannelMessages::get_or_create(channel_id).begin_load(jump));
        self.notify_change();
        false
    }

    /// What is wanted is here already, in the window or beside it.
    pub fn handle_load_messages_success_cached(
        &self,
        channel_id: Id,
        jump: Option<&JumpOptions>,
        before: Option<Id>,
        after: Option<Id>,
        limit: u32,
    ) -> bool {
        let messages = ChannelMessages::get_or_create(channel_id);
        let limit = limit as usize;
        let target = jump.and_then(|jump| jump.message_id);
        self.commit_messages(match (jump, target) {
            (Some(jump), _) if jump.present => messages.jump_to_live_edge(limit),
            (Some(jump), Some(message_id)) => messages.jump_to_message(message_id, jump),
            _ if before.is_some() || after.is_some() => messages.drain_buffered_side(before.is_some(), limit),
            _ => messages,
        });
        self.notify_change();
        false
    }

    /// `page` holds what the source spreads over the action.
    pub fn handle_load_messages_success(&self, channel_id: Id, page: &LoadCompleteOptions) -> bool {
        let loaded = ChannelMessages::get_or_create(channel_id).apply_loaded_window(page);
        self.commit_messages(loaded);
        self.notify_change();
        if page.cached {
            self.refetch_stale_window(channel_id, page.jump.clone());
        }
        false
    }

    fn refetch_stale_window(&self, channel_id: Id, jump: Option<JumpOptions>) -> bool {
        if !connection().connected.get() || selected_channel().current_channel_id() != Some(channel_id) {
            return false;
        }
        let now = base::time::now();
        {
            let mut refetched_at = self.stale_window_refetched_at.borrow_mut();
            if now - refetched_at.get(&channel_id).copied().unwrap_or(0.0) < STALE_WINDOW_REFETCH_INTERVAL_MS {
                return false;
            }
            refetched_at.insert(channel_id, now);
        }
        commands::fetch_messages(channel_id, MAX_MESSAGES_PER_CHANNEL, jump, true);
        true
    }

    pub fn handle_load_messages_failure(&self, channel_id: Id) -> bool {
        self.commit_messages(ChannelMessages::get_or_create(channel_id).with_patch(|patch| {
            patch.loading_more = false;
            patch.error = true;
        }));
        self.notify_change();
        false
    }

    pub fn handle_load_messages_blocked(&self, channel_id: Id) -> bool {
        let messages = ChannelMessages::get_or_create(channel_id);
        if !messages.loading_more && !messages.error {
            return false;
        }
        self.commit_messages(messages.with_patch(|patch| {
            patch.loading_more = false;
            patch.error = false;
        }));
        self.notify_change();
        true
    }

    pub fn handle_clear_jump_target(&self, channel_id: Id, clear_return_target: bool) -> bool {
        let Some(messages) = self.get_cached_messages(channel_id) else { return false };
        let has_target = messages.jump_destination_id.is_some()
            || messages.has_jumped
            || (clear_return_target && messages.jump_return_message_id.is_some());
        if has_target {
            self.commit_messages(messages.clear_jump_target(clear_return_target));
            self.notify_change();
        }
        has_target
    }
}
