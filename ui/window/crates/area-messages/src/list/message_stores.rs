// SPDX-License-Identifier: AGPL-3.0-or-later

//! What `ui_base::scroll_manager` asks of messages, answered by the stores.

use base::constants::jump_constants::jump_types;
use base::Id;
use state::boot_state;
use state::messaging::channel_messages::ChannelMessages;
use state::messaging::message_commands::{self, FetchMessagesOptions, JumpToMessageOptions};
use state::messaging::messaging_messages::PendingJumpDispatch;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::{messaging_messages, navigation};
use std::rc::Rc;
use ui_base::scroll_manager::{Jump, JumpType, Location, MessageStores, MessageWindow, RestoredScroll};

pub struct Window(pub Rc<ChannelMessages>);

impl MessageWindow for Window {
    fn channel_id(&self) -> Id {
        self.0.channel_id
    }
    fn ready(&self) -> bool {
        self.0.ready
    }
    fn loading_more(&self) -> bool {
        self.0.loading_more
    }
    fn has_more_before(&self) -> bool {
        self.0.has_more_before
    }
    fn has_more_after(&self) -> bool {
        self.0.has_more_after
    }
    fn cached(&self) -> bool {
        self.0.cached
    }
    fn len(&self) -> usize {
        self.0.length()
    }
    fn id_at(&self, index: usize) -> Option<Id> {
        self.0.messages().get(index).map(|message| message.id)
    }
    fn last_is_sending(&self) -> bool {
        self.0.last().is_some_and(|message| message.is_sending())
    }
    fn has(&self, id: Id) -> bool {
        self.0.has(id, true)
    }
    fn jump(&self) -> Jump {
        let messages = &*self.0;
        Jump {
            destination_id: messages.jump_destination_id,
            destination_offset: messages.jump_destination_offset as i64,
            ticket: messages.jump_ticket,
            kind: match messages.jump_type {
                jump_types::INSTANT => JumpType::Instant,
                jump_types::NONE => JumpType::None,
                _ => JumpType::Animated,
            },
            highlight: messages.jump_highlight,
            landed_at_live_edge: messages.landed_at_live_edge,
            return_message_id: messages.jump_return_message_id,
            return_channel_id: messages.jump_return_channel_id,
            return_guild_id: messages.jump_return_guild_id,
        }
    }
    fn index_of(&self, id: Id) -> Option<usize> {
        self.0.index_of(id)
    }
}

pub struct Stores;

impl MessageStores for Stores {
    fn fetch_messages(&self, channel_id: Id, before: Option<Id>, after: Option<Id>, limit: u32) {
        message_commands::fetch_messages(channel_id, before, after, limit, None, FetchMessagesOptions::default());
    }
    fn jump_to_live_edge(&self, channel_id: Id, limit: u32) {
        message_commands::jump_to_live_edge(channel_id, Some(limit));
    }
    fn clear_jump_target(&self, channel_id: Id, clear_return_target: bool) {
        messaging_messages().handle_clear_jump_target(channel_id, clear_return_target);
    }
    // No messages are put off (`state::boot_state`).
    fn has_deferred_older_messages(&self, _: Id) -> bool {
        false
    }
    fn prepend_deferred_older_messages(&self, _: Id, _: usize) {}
    fn jump_to_message(&self, channel_id: Id, message_id: Id) {
        message_commands::jump_to_message(JumpToMessageOptions {
            channel_id,
            message_id,
            flash: Some(false),
            jump_type: Some(jump_types::INSTANT),
            ..JumpToMessageOptions::default()
        });
    }
    fn set_pending_jump(&self, channel_id: Id, message_id: Id) {
        let dispatch = PendingJumpDispatch {
            message_id,
            flash: Some(false),
            jump_type: Some(jump_types::INSTANT),
            ..PendingJumpDispatch::default()
        };
        messaging_messages().set_pending_jump_dispatch(channel_id, dispatch);
    }
    fn navigate_to_message(&self, guild_id: Option<Id>, channel_id: Id, message_id: Id) {
        navigation_commands::navigate_to_message(guild_id, channel_id, message_id, NavigationMode::Replace);
    }
    fn location(&self) -> Location {
        let at = navigation();
        Location { guild_id: at.guild_id(), channel_id: at.channel_id(), message_id: at.message_id() }
    }
    fn take_restored_scroll(&self, channel_id: Id) -> Option<RestoredScroll> {
        boot_state::take_restored_scroll(channel_id).map(|scroll| match scroll {
            boot_state::RestoredScroll::Bottom => RestoredScroll::Bottom,
            boot_state::RestoredScroll::Anchor { message_id, offset_px } => RestoredScroll::Anchor { message_id, offset_px },
        })
    }
    fn after_boot_reveal(&self, task: Box<dyn FnOnce()>) {
        boot_state::after_boot_reveal(task);
    }
}
