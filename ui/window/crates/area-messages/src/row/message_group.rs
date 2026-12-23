// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageGroup.tsx

use super::channel_message::{ChannelMessage, MessageBehaviorOverrides};
use super::message_view_context::MessagePreviewContext;
use super::unread_divider_slot::UnreadDividerSlot;
use base::Id;
use state::{Channel, Message};
use std::rc::Rc;
use view::prelude::*;

/// What is around one message of a group, when it is not the usual `listitem`.
#[derive(Clone)]
pub struct MessageGroupRenderWrapper {
    pub message: Rc<Message>,
    pub index: usize,
    pub is_group_start: bool,
    pub children: Node,
    pub class_name: Option<Str>,
}

/// Messages of one person that follow each other. Drawn again only when one of its props changes.
#[component]
pub fn MessageGroup(
    messages: Vec<Rc<Message>>,
    channel: Rc<Channel>,
    on_edit: Option<Callback<HtmlElement>>,
    jump_ticket: Option<u32>,
    highlighted_message_id: Option<Id>,
    message_display_compact: bool,
    flash_key: Option<u32>,
    show_unread_divider_slots: bool,
    unread_divider_before_message_id: Option<Id>,
    id_prefix: Option<Str>,
    message_row_class_name: Option<Str>,
    message_actions_class_name: Option<Str>,
    render_message_actions: Option<Callback<Rc<Message>, Node>>,
    suppress_message_actions: bool,
    preview_context: Option<MessagePreviewContext>,
    behavior_overrides: Option<MessageBehaviorOverrides>,
    render_message_wrapper: Option<Callback<MessageGroupRenderWrapper, Node>>,
    get_message_heading_activate: Option<Callback<Rc<Message>, Option<Callback>>>,
) -> Node {
    let _ = flash_key; // Only makes the group draw again.
    let behavior_overrides = if suppress_message_actions {
        Some(MessageBehaviorOverrides {
            disable_context_menu: true,
            disable_double_click: true,
            ..behavior_overrides.unwrap_or_default()
        })
    } else {
        behavior_overrides
    };
    let row = |index: usize, message: &Rc<Message>| {
        let is_group_start = index == 0;
        let previous = index.checked_sub(1).and_then(|before| messages.get(before)).cloned();
        let content = jsx! {
            <>
                <ChannelMessage channel={&channel} message={message} prevMessage={previous} onEdit={on_edit.clone()}
                    shouldGroup={!is_group_start} isJumpTarget={highlighted_message_id == Some(message.id)}
                    compact={message_display_compact} idPrefix={id_prefix.clone()}
                    behaviorOverrides={behavior_overrides.clone()} suppressMessageActions={suppress_message_actions}
                    previewContext={preview_context}
                    onHeadingActivate={get_message_heading_activate.as_ref().and_then(|get| get.call(message.clone()))} />
                {render_message_actions.as_ref().map(|render| jsx! {
                    <div className={message_actions_class_name.clone()} data-flx="channel.message-group.rendered-messages.div">
                        {render.call(message.clone())}
                    </div>
                })}
            </>
        };
        let slot = show_unread_divider_slots.then(|| jsx! {
            <UnreadDividerSlot beforeId={message.id} visible={unread_divider_before_message_id == Some(message.id)} />
        });
        let row = match &render_message_wrapper {
            Some(render) => render.call(MessageGroupRenderWrapper {
                message: message.clone(),
                index,
                is_group_start,
                children: content,
                class_name: message_row_class_name.clone(),
            }),
            None => jsx! {
                <div data-message-index={index} data-message-id={message.id.to_string()}
                    data-is-group-start={is_group_start.to_string()} className={message_row_class_name.clone()} role="listitem"
                    data-flx="channel.message-group.rendered-messages.div--2">
                    {content}
                </div>
            },
        };
        Node::keyed_fragment(Some(message.id.to_string().into()), vec![slot.into_node(), row])
    };
    let rows: Vec<Node> = messages.iter().enumerate().map(|(index, message)| row(index, message)).collect();
    jsx! {
        <div data-jump-sequence-id={jump_ticket} data-group-id={messages.first().map(|message| message.id.to_string())}
            data-flx="channel.message-group.group">
            {rows}
        </div>
    }
}
