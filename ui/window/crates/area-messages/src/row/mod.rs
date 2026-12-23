// SPDX-License-Identifier: AGPL-3.0-or-later

//! One message and everything in it.

pub mod blocked_message_groups;
pub mod channel_divider;
pub mod channel_message;
pub mod message_group;
pub mod message_grouping_utils;
pub mod message_node_selectors;
pub mod message_view_context;
pub mod unread_divider_slot;

pub use blocked_message_groups::{BlockedMessageGroups, CollapsedVariant};
pub use channel_divider::ChannelDivider;
pub use channel_message::{ChannelMessage, MessageBehaviorOverrides};
pub use message_group::{MessageGroup, MessageGroupRenderWrapper};
pub use message_grouping_utils::*;
pub use message_view_context::*;
pub use unread_divider_slot::UnreadDividerSlot;

pub fn register() {}
