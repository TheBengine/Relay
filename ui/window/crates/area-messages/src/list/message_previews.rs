// SPDX-License-Identifier: AGPL-3.0-or-later

//! Messages in the lists of other areas: pins, inbox. The part of `UnreadChannelsContent.tsx` that draws the stream is here.

use super::channel_message_stream::{render_channel_stream, ChannelStreamView};
use crate::row::{
    create_channel_stream, get_collapsed_group_version, is_new_message_group, ChannelMessage, MessageBehaviorOverrides,
    MessagePreviewContext, MessagePreviewOverrides, StreamOptions,
};
use base::Id;
use state::slots::{self, MessagePreview, MessageStreamPreview, MessagesInSettings};
use state::{advanced_settings, user_settings, Channel, Message};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use view::prelude::*;

pub fn register() {
    slots::MESSAGE_PREVIEW.fill(|MessagePreview { message, channel, on_heading_activate }| {
        let readonly =
            MessageBehaviorOverrides { disable_context_menu: true, disable_double_click: true, ..Default::default() };
        jsx! {
            <ChannelMessage message={message} channel={channel} previewContext={MessagePreviewContext::ListPopout}
                behaviorOverrides={readonly} suppressMessageActions={true} onHeadingActivate={on_heading_activate} />
        }
    });
    slots::MESSAGES_IN_SETTINGS.fill(|MessagesInSettings { channel, messages, username_color }| {
        let compact = user_settings().get_message_display_compact();
        let overrides = username_color.map(|color| MessagePreviewOverrides { username_color: Some(color), ..Default::default() });
        let rows = messages.iter().enumerate().map(|(index, message)| {
            let previous = index.checked_sub(1).map(|index| messages[index].clone());
            let should_group = !compact && !is_new_message_group(previous.as_deref(), message);
            jsx! {
                <ChannelMessage key={message.id.to_string()} channel={channel.clone()} message={message.clone()} prevMessage={previous}
                    previewContext={MessagePreviewContext::Settings} previewOverrides={overrides.clone()} shouldGroup={should_group} />
            }
        });
        rows.collect::<Vec<_>>().into_node()
    });
    slots::MESSAGE_STREAM_PREVIEW.fill(|asked| {
        let MessageStreamPreview { channel, messages, oldest_unread_message_id, .. } = asked;
        jsx! {
            <StreamPreview channel={channel} messages={messages} oldestUnreadMessageId={oldest_unread_message_id}
                messageRowClassName={asked.message_row_class_name} messageActionsClassName={asked.message_actions_class_name}
                dateDividerClassName={asked.date_divider_class_name} renderMessageActions={asked.render_message_actions}
                onHeadingActivate={asked.on_heading_activate} />
        }
    });
}

#[component]
fn StreamPreview(
    channel: Rc<Channel>,
    messages: Rc<[Rc<Message>]>,
    oldest_unread_message_id: Option<Id>,
    message_row_class_name: Str,
    message_actions_class_name: Str,
    date_divider_class_name: Str,
    render_message_actions: Callback<Rc<Message>, Node>,
    on_heading_activate: Callback<Id>,
) -> Node {
    let compact = user_settings().get_message_display_compact();
    // Followed: with it groups fold and unfold.
    get_collapsed_group_version();
    let hide_blocked = advanced_settings().hide_blocked_messages();
    if messages.is_empty() || oldest_unread_message_id.is_none() {
        return Node::Empty;
    }
    let options = StreamOptions { oldest_unread_message_id, treat_spam: true, hide_blocked, ..Default::default() };
    let stream = create_channel_stream(messages.iter(), options);
    let activate = Callback::new(move |message: Rc<Message>| {
        let on_heading_activate = on_heading_activate.clone();
        Some(Callback::new(move |()| on_heading_activate.call(message.id)))
    });
    let view = ChannelStreamView {
        message_display_compact: compact,
        message_group_spacing: accessibility().message_group_spacing_value(compact),
        message_row_class_name: Some(message_row_class_name),
        message_actions_class_name: Some(message_actions_class_name),
        render_message_actions: Some(render_message_actions),
        suppress_message_actions: true,
        preview_context: Some(MessagePreviewContext::ListPopout),
        date_divider_class_name: Some(date_divider_class_name),
        suppress_unread_indicator: true,
        get_message_heading_activate: Some(activate),
        ..ChannelStreamView::new(channel)
    };
    jsx! { <>{render_channel_stream(&stream, &view)}</> }
}
