// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/NotificationAutoAck.ts

//! Which channels are read as their messages come: the open one, looked at and scrolled to its end.

use crate::notification::auto_ack_visibility::{
    is_guild_voice_like_channel_type, is_text_chat_visible_for_auto_ack, TextChatVisibleForAutoAckOptions,
};
use crate::notification::notification_auto_ack_state_machine::{
    transition_auto_ack_window_snapshot, AutoAckWindowCommand, AutoAckWindowConditions, AutoAckWindowSnapshot,
};
use crate::{channels, navigation, read_states, selected_channel, slots};
use base::Id;
use host::log::Logger;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use ui_base::state::dimension::dimension;

const LOGGER: Logger = Logger::new("AutoAck");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Window,
    ThreadPanel,
}

#[derive(Default)]
pub struct NotificationAutoAckStore {
    window_channels: RefCell<HashMap<Place, HashSet<Id>>>,
    window_snapshots: RefCell<HashMap<Place, AutoAckWindowSnapshot>>,
}

rx::store!(pub fn notification_auto_ack() -> NotificationAutoAckStore = NotificationAutoAckStore::default(););

fn is_window_focused() -> bool {
    slots::WINDOW_IS_FOCUSED.is_filled() && slots::WINDOW_IS_FOCUSED.call(())
}

fn is_media_viewer_open() -> bool {
    slots::MEDIA_VIEWER_IS_OPEN.is_filled() && slots::MEDIA_VIEWER_IS_OPEN.call(())
}

fn is_acked_manually(channel_id: Id) -> bool {
    read_states().get_if_exists(channel_id).is_some_and(|state| state.acked_manually.get())
}

fn window_conditions() -> AutoAckWindowConditions {
    let channel_id = selected_channel().current_channel_id();
    let is_focused = is_window_focused();
    let Some(id) = channel_id else { return AutoAckWindowConditions::default() };
    let is_at_bottom = dimension().channel_pinned_to_end(id);
    let channel_type = channels().get_channel(id).map(|channel| channel.kind);
    let is_guild_voice_call_expanded = channel_type.is_some_and(is_guild_voice_like_channel_type)
        && (!slots::GUILD_VOICE_CALL_IS_EXPANDED.is_filled() || slots::GUILD_VOICE_CALL_IS_EXPANDED.call(id));
    let scope_key =
        if slots::CALL_FULLSCREEN_SCOPE_KEY.is_filled() { slots::CALL_FULLSCREEN_SCOPE_KEY.call(()) } else { None };
    let is_text_chat_visible = is_text_chat_visible_for_auto_ack(TextChatVisibleForAutoAckOptions {
        channel_id: id,
        channel_type,
        is_guild_voice_call_expanded,
        active_voice_call_fullscreen_scope_key: scope_key.as_deref(),
    });
    let is_covered = is_media_viewer_open();
    let can_auto_ack = !is_acked_manually(id) && is_focused && is_text_chat_visible && !is_covered;
    AutoAckWindowConditions { channel_id, is_at_bottom, can_auto_ack }
}

fn thread_panel_conditions() -> AutoAckWindowConditions {
    let channel_id = navigation().thread_id();
    let Some(id) = channel_id else { return AutoAckWindowConditions::default() };
    let is_at_bottom = dimension().channel_pinned_to_end(id);
    let (is_focused, is_covered) = (is_window_focused(), is_media_viewer_open());
    AutoAckWindowConditions { channel_id, is_at_bottom, can_auto_ack: !is_acked_manually(id) && is_focused && !is_covered }
}

impl NotificationAutoAckStore {
    fn update_auto_ack_state(&self, place: Place, conditions: AutoAckWindowConditions) {
        let previous = self.window_snapshots.borrow().get(&place).cloned().unwrap_or_default();
        let snapshot = transition_auto_ack_window_snapshot(&previous, conditions);
        let commands = snapshot.commands.clone();
        self.window_snapshots.borrow_mut().insert(place, snapshot);
        for command in commands {
            match command {
                AutoAckWindowCommand::Enable(channel_id) => self.enable_automatic_ack(channel_id, place),
                AutoAckWindowCommand::Disable(channel_id) => self.disable_automatic_ack(channel_id, place),
            }
        }
    }

    fn enable_automatic_ack(&self, channel_id: Id, place: Place) {
        if channels().get_channel(channel_id).is_none() {
            LOGGER.debug(format!("Ignoring enableAutomaticAck for non-existent channel {channel_id}"));
        } else if self.window_channels.borrow_mut().entry(place).or_default().insert(channel_id) {
            LOGGER.debug(format!("Enabled automatic ack for {channel_id} in {place:?}"));
        }
    }

    fn disable_automatic_ack(&self, channel_id: Id, place: Place) {
        let removed = self.window_channels.borrow_mut().get_mut(&place).is_some_and(|channels| channels.remove(&channel_id));
        if removed {
            LOGGER.debug(format!("Disabled automatic ack for {channel_id} in {place:?}"));
        }
    }

    pub fn is_automatic_ack_enabled(&self, channel_id: Id) -> bool {
        self.window_channels.borrow().values().any(|channels| channels.contains(&channel_id))
    }

    pub fn disable_for_channel(&self, channel_id: Id) {
        self.disable_automatic_ack(channel_id, Place::Window);
        self.disable_automatic_ack(channel_id, Place::ThreadPanel);
    }
}

/// Not a `reaction`: the same conditions count again, as after [`NotificationAutoAckStore::disable_for_channel`].
fn follow(place: Place, conditions: fn() -> AutoAckWindowConditions) {
    rx::autorun(move || {
        let conditions = conditions();
        rx::untracked(|| notification_auto_ack().update_auto_ack_state(place, conditions));
    })
    .forever();
}

pub fn start() {
    follow(Place::Window, window_conditions);
    follow(Place::ThreadPanel, thread_panel_conditions);
}
