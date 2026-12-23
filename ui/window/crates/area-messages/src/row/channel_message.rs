// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessage.tsx

use super::message_view_context::{MessagePreviewContext, MessagePreviewOverrides};
use state::{Channel, Message};
use std::rc::Rc;
use view::prelude::*;

/// What a preview decides instead of the stores.
#[derive(Clone, PartialEq, Default)]
pub struct MessageBehaviorOverrides {
    pub message_group_spacing: Option<f64>,
    pub message_display_compact: Option<bool>,
    pub is_editing: Option<bool>,
    pub is_replying: Option<bool>,
    pub is_highlight: Option<bool>,
    pub force_unknown_message_type: Option<bool>,
    pub context_menu_open: bool,
    pub disable_context_menu: bool,
    pub disable_context_menu_tracking: bool,
    pub disable_double_click: bool,
}

/// `Message`: one message with everything in it.
#[component]
pub fn ChannelMessage(
    channel: Rc<Channel>,
    message: Rc<Message>,
    prev_message: Option<Rc<Message>>,
    on_edit: Option<Callback<HtmlElement>>,
    preview_context: Option<MessagePreviewContext>,
    should_group: bool,
    preview_overrides: Option<MessagePreviewOverrides>,
    remove_top_spacing: bool,
    is_jump_target: bool,
    behavior_overrides: Option<MessageBehaviorOverrides>,
    compact: Option<bool>,
    id_prefix: Option<Str>,
    suppress_message_actions: bool,
    on_heading_activate: Option<Callback>,
) -> Node {
    let _ = (channel, message, prev_message, on_edit, preview_context, should_group, preview_overrides, remove_top_spacing);
    let _ = (is_jump_target, behavior_overrides, compact, id_prefix, suppress_message_actions, on_heading_activate);
    ().into_node()
}
