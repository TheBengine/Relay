// SPDX-License-Identifier: AGPL-3.0-or-later

//! One message and everything in it.

pub mod author_popout;
pub mod blocked_message_groups;
pub mod channel_divider;
pub mod channel_message;
pub mod compact_message_layout;
pub mod embed_render_utils;
pub mod failed_message_display_utils;
pub mod message_accessible_name;
pub mod message_author_info;
pub mod message_avatar;
pub mod message_component_utils;
pub mod message_edit_content_utils;
pub mod message_group;
pub mod message_grouping_utils;
pub mod message_hover_state;
pub mod message_hover_tracking;
pub mod message_node_selectors;
pub mod message_timeout_indicator;
pub mod message_username;
pub mod message_view_context;
pub mod reply_preview;
pub mod role_icon;
pub mod system_message;
pub mod system_message_utils;
pub mod system_messages;
pub mod timestamp_with_tooltip;
pub mod unknown_message;
pub mod unread_divider_slot;
pub mod user_message;

use state::{channels, Message};
use std::rc::Rc;
use view::prelude::*;

pub use blocked_message_groups::{BlockedMessageGroups, CollapsedVariant};
pub use channel_divider::ChannelDivider;
pub use channel_message::{ChannelMessage, MessageBehaviorOverrides};
pub use message_group::{MessageGroup, MessageGroupRenderWrapper};
pub use message_grouping_utils::*;
pub use message_view_context::*;
pub use role_icon::RoleIcon;
pub use system_message::{SystemMessage, SystemMessageUsername};
pub use timestamp_with_tooltip::TimestampWithTooltip;
pub use unread_divider_slot::UnreadDividerSlot;

/// A message in a question about it, as in ConfirmModal.tsx.
fn preview(message: Rc<Message>) -> Node {
    let Some(channel) = channels().get_channel(message.channel_id) else { return Node::Empty };
    let overrides = MessageBehaviorOverrides {
        is_editing: Some(false),
        is_highlight: Some(false),
        disable_context_menu: true,
        disable_double_click: true,
        disable_context_menu_tracking: true,
        ..Default::default()
    };
    jsx! {
        <ChannelMessage channel={channel} message={message} previewContext={MessagePreviewContext::ListPopout} removeTopSpacing
            behaviorOverrides={overrides} />
    }
}

pub fn register() {
    state::slots::MESSAGE_PREVIEW.fill(preview);
    state::slots::SYSTEM_MESSAGE_TEXT.fill(|message| system_message_utils::stringify(&message));
}
