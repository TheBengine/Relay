// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod auto_ack_visibility;
pub mod inbox;
pub mod inbox_commands;
pub mod mention_feed;
pub mod mention_feed_filters;
pub mod mention_frecency;
pub mod mention_reply_preference_utils;
pub mod message_notification_level;
pub mod message_notification_preview;
#[allow(clippy::module_inception)] // the name of the source's store
pub mod notification;
pub mod notification_auto_ack;
pub mod notification_auto_ack_state_machine;
pub mod notification_utils;
pub mod recent_mention_commands;
pub mod sound;
pub mod sound_commands;
pub mod sound_utils;
pub mod unread_channels;
