// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SearchResultMessageList.tsx

use super::blocked_message_groups::{BlockedMessageGroups, CollapsedVariant};
use super::channel_message::MessageBehaviorOverrides;
use super::message_group::MessageGroupRenderWrapper;
use super::message_grouping_utils::{
    get_collapsed_group_type, is_new_message_group, ChannelStreamItem, ChannelStreamType, StreamContent,
};
use super::message_view_context::MessagePreviewContext;
use base::Id;
use state::{slots, Message};
use std::rc::Rc;
use view::prelude::*;

enum ListItem {
    Message(Rc<Message>),
    /// Named after its first message.
    Collapsed { key: Id, kind: ChannelStreamType, items: Vec<ChannelStreamItem> },
}

fn build_search_result_list_items(messages: &[Rc<Message>]) -> Vec<ListItem> {
    let mut all: Vec<ListItem> = Vec::new();
    for message in messages {
        let Some(found) = get_collapsed_group_type(message, true) else {
            all.push(ListItem::Message(message.clone()));
            continue;
        };
        if !matches!(all.last(), Some(ListItem::Collapsed { kind, .. }) if *kind == found) {
            all.push(ListItem::Collapsed { key: message.id, kind: found, items: Vec::new() });
        }
        if let Some(ListItem::Collapsed { items, .. }) = all.last_mut() {
            let last = items.last();
            let before = last.and_then(ChannelStreamItem::message).map(Rc::as_ref);
            let group = last.and_then(|item| item.group_id).filter(|_| !is_new_message_group(before, message));
            let mut item = ChannelStreamItem::new(ChannelStreamType::Message, StreamContent::Message(message.clone()));
            item.group_id = Some(group.unwrap_or(message.id));
            items.push(item);
        }
    }
    all
}

#[component]
pub fn SearchResultMessageList(
    list: slots::MessageResults,
    behavior: Option<MessageBehaviorOverrides>,
    /// Around a message of a folded group.
    wrapper: Option<Callback<MessageGroupRenderWrapper, Node>>,
) -> Node {
    let items = build_search_result_list_items(&list.messages);
    let rows = items.into_iter().map(|item| match item {
        ListItem::Message(message) => {
            let key = message.id.to_string();
            Node::keyed_fragment(Some(key.into()), vec![list.render_message.call(message)])
        }
        ListItem::Collapsed { key, kind, items } => {
            let is_spam = kind == ChannelStreamType::MessageGroupSpammer;
            let (variant, name) =
                if is_spam { (CollapsedVariant::Spammer, "spammer") } else { (CollapsedVariant::Blocked, "blocked") };
            let change = list.on_reveal.clone();
            jsx! {
                <BlockedMessageGroups
                    key={format!("{name}-{key}")}
                    channel={list.channel.clone()}
                    messageGroups={items}
                    revealed={list.revealed.contains(&key)}
                    compact={false}
                    messageGroupSpacing={8.0}
                    onReveal={move |message: Option<Id>| change.call((key, message.is_some()))}
                    variant={variant}
                    className={list.collapsed_class_name.clone()}
                    messagePreviewContext={MessagePreviewContext::ListPopout}
                    messageBehaviorOverrides={behavior.clone()}
                    renderMessageWrapper={wrapper.clone()}
                    messageActionsClassName={list.message_actions_class_name.clone()}
                    renderMessageActions={list.render_message_actions.clone()}
                />
            }
        }
    });
    Node::fragment(rows.collect())
}
