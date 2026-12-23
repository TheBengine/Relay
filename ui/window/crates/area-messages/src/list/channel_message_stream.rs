// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessageStream.tsx and ChannelMessageStreamUtils.ts

use crate::row::{
    BlockedMessageGroups, ChannelDivider, ChannelStreamItem, ChannelStreamType, CollapsedVariant, MessageGroup,
    MessagePreviewContext,
};
use base::constants::channel_constants::message_types;
use base::Id;
use css::ChannelMessages as styles;
use state::{Channel, Message};
use std::rc::Rc;
use ui_base::scroll_manager::message_node_selectors::CHANNEL_MESSAGE_ID_PREFIX;
use view::prelude::*;

/// The props of `renderChannelStream`.
#[derive(Clone)]
pub struct ChannelStreamView {
    pub channel: Rc<Channel>,
    pub highlighted_message_id: Option<Id>,
    pub message_display_compact: bool,
    pub message_group_spacing: f64,
    pub unblurred_message_id: Option<Id>,
    pub on_message_edit: Option<Callback<HtmlElement>>,
    pub on_reveal: Option<Callback<Option<Id>>>,
    pub message_row_class_name: Option<Str>,
    pub message_actions_class_name: Option<Str>,
    pub render_message_actions: Option<Callback<Rc<Message>, Node>>,
    pub suppress_message_actions: bool,
    pub preview_context: Option<MessagePreviewContext>,
    pub date_divider_class_name: Option<Str>,
    pub suppress_unread_indicator: bool,
    pub get_message_heading_activate: Option<Callback<Rc<Message>, Option<Callback>>>,
}

impl ChannelStreamView {
    pub fn new(channel: Rc<Channel>) -> Self {
        Self {
            channel,
            highlighted_message_id: None,
            message_display_compact: false,
            message_group_spacing: 0.0,
            unblurred_message_id: None,
            on_message_edit: None,
            on_reveal: None,
            message_row_class_name: None,
            message_actions_class_name: None,
            render_message_actions: None,
            suppress_message_actions: false,
            preview_context: None,
            date_divider_class_name: None,
            suppress_unread_indicator: false,
            get_message_heading_activate: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum GroupKind {
    System,
    Regular,
}

fn kind_of(message: &Message) -> GroupKind {
    if message.kind == message_types::DEFAULT || message.kind == message_types::REPLY {
        GroupKind::Regular
    } else {
        GroupKind::System
    }
}

pub fn get_unread_divider_before_message_id(items: &[&ChannelStreamItem], suppress_unread_indicator: bool) -> Option<Id> {
    let item = items.iter().find(|item| item.show_unread_divider_before && !suppress_unread_indicator)?;
    item.message().map(|message| message.id)
}

struct Drawing<'a> {
    view: &'a ChannelStreamView,
    nodes: Vec<Node>,
    pending: Vec<&'a ChannelStreamItem>,
    pending_group_id: Option<Id>,
    last_kind: Option<GroupKind>,
    spacers: usize,
}

impl Drawing<'_> {
    fn spacer(&mut self, next: GroupKind, key: String, next_has_unread_divider: bool) {
        let Some(last) = self.last_kind.filter(|_| self.view.message_group_spacing > 0.0 && !next_has_unread_divider) else {
            return;
        };
        let both_system = last == GroupKind::System && next == GroupKind::System;
        let class = if both_system { styles::groupSpacerHalf } else { styles::groupSpacer };
        self.nodes.push(jsx! {
            <div key={format!("group-spacer-{key}-{}", self.spacers)} className={class} aria-hidden="true"
                data-flx="channel.channel-message-stream.push-spacer-if-needed.div" />
        });
        self.spacers += 1;
    }

    fn flush(&mut self) {
        let items = std::mem::take(&mut self.pending);
        let group_id = self.pending_group_id.take();
        let messages: Vec<Rc<Message>> = items.iter().filter_map(|item| item.message().cloned()).collect();
        let Some(first) = messages.first().cloned() else { return };
        let view = self.view;
        let key = group_id.unwrap_or(first.id).to_string();
        let kind = kind_of(&first);
        let unread_before = get_unread_divider_before_message_id(&items, view.suppress_unread_indicator);
        self.spacer(kind, key.clone(), unread_before == Some(first.id));
        self.nodes.push(jsx! {
            <MessageGroup key={key} messages={messages} channel={view.channel.clone()} onEdit={view.on_message_edit.clone()}
                highlightedMessageId={view.highlighted_message_id} messageDisplayCompact={view.message_display_compact}
                flashKey={items.iter().rev().find_map(|item| item.flash_key)} showUnreadDividerSlots={true}
                unreadDividerBeforeMessageId={unread_before} idPrefix={CHANNEL_MESSAGE_ID_PREFIX}
                messageRowClassName={view.message_row_class_name.clone()}
                messageActionsClassName={view.message_actions_class_name.clone()}
                renderMessageActions={view.render_message_actions.clone()}
                suppressMessageActions={view.suppress_message_actions} previewContext={view.preview_context}
                getMessageHeadingActivate={view.get_message_heading_activate.clone()} />
        });
        self.last_kind = Some(kind);
    }

    fn divider(&mut self, index: usize, item: &ChannelStreamItem) {
        let is_unread = item.unread_id.is_some() && !self.view.suppress_unread_indicator;
        let text = item.text();
        let is_date = !text.is_empty();
        let key = item.content_key.clone().filter(|key| !key.is_empty());
        self.nodes.push(jsx! {
            <ChannelDivider key={key.unwrap_or_else(|| format!("divider-{index}").into())} spacing={if is_date { 16.0 } else { 0.0 }}
                red={is_unread} isDate={is_date} id={is_unread.then_some("new-messages-bar")}
                className={self.view.date_divider_class_name.clone()}
                data-flx="channel.channel-message-stream.render-channel-stream.divider">
                {text}
            </ChannelDivider>
        });
        self.last_kind = None;
    }

    fn collapsed(&mut self, item: &ChannelStreamItem, variant: CollapsedVariant) {
        let view = self.view;
        let key = item.key.map(|key| key.to_string()).unwrap_or_default();
        self.spacer(GroupKind::Regular, key.clone(), false);
        self.nodes.push(jsx! {
            <BlockedMessageGroups key={key} revealed={item.key.is_some() && item.key == view.unblurred_message_id}
                messageGroups={item.items().to_vec()} hasUnread={item.has_unread && !view.suppress_unread_indicator}
                onReveal={view.on_reveal.clone().unwrap_or_else(|| Callback::new(|_| ()))}
                compact={view.message_display_compact} channel={view.channel.clone()}
                messageGroupSpacing={view.message_group_spacing} variant={variant}
                suppressUnreadIndicator={view.suppress_unread_indicator} />
        });
        self.last_kind = Some(GroupKind::Regular);
    }
}

pub fn render_channel_stream(stream: &[ChannelStreamItem], view: &ChannelStreamView) -> Vec<Node> {
    let mut drawing =
        Drawing { view, nodes: Vec::new(), pending: Vec::new(), pending_group_id: None, last_kind: None, spacers: 0 };
    for (index, item) in stream.iter().enumerate() {
        if let Some(message) = item.message() {
            let group_id = item.group_id.unwrap_or(message.id);
            if drawing.pending_group_id.is_some_and(|pending| pending != group_id) {
                drawing.flush();
            }
            drawing.pending_group_id.get_or_insert(group_id);
            drawing.pending.push(item);
            continue;
        }
        drawing.flush();
        match item.kind {
            ChannelStreamType::Divider => drawing.divider(index, item),
            ChannelStreamType::MessageGroupBlocked => drawing.collapsed(item, CollapsedVariant::Blocked),
            ChannelStreamType::MessageGroupSpammer => drawing.collapsed(item, CollapsedVariant::Spammer),
            ChannelStreamType::Message | ChannelStreamType::MessageGroupIgnored => {}
        }
    }
    drawing.flush();
    drawing.nodes
}
