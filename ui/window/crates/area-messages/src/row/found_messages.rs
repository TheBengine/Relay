// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SearchResultMessageList.tsx and hooks/useSearchResultCollapsedGroups.ts

//! Found messages of one channel. Which folded groups are open is kept here, not by the search.

use super::blocked_message_groups::{BlockedMessageGroups, CollapsedVariant};
use super::channel_message::{ChannelMessage, MessageBehaviorOverrides};
use super::message_group::MessageGroupRenderWrapper;
use super::message_grouping_utils::{
    get_collapsed_group_type, get_collapsed_message_group_key, is_new_message_group, ChannelStreamItem, ChannelStreamType,
};
use super::message_view_context::{CollapsedMessageVisibility, MessagePreviewContext, COLLAPSED_MESSAGE_VISIBILITY};
use base::Id;
use state::slots::SearchResultMessages;
use state::{Channel, Message};
use std::rc::Rc;
use view::prelude::*;

enum Item {
    Message(Rc<Message>),
    Collapsed { key: Id, variant: CollapsedVariant, items: Vec<ChannelStreamItem> },
}

fn build_items(messages: &[Rc<Message>]) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut previous: Option<&Rc<Message>> = None;
    let mut group_id = None;
    for message in messages {
        let Some(kind) = get_collapsed_group_type(message, true) else {
            items.push(Item::Message(message.clone()));
            previous = None;
            continue;
        };
        let wanted = match kind {
            ChannelStreamType::MessageGroupSpammer => CollapsedVariant::Spammer,
            _ => CollapsedVariant::Blocked,
        };
        if !matches!(items.last(), Some(Item::Collapsed { variant, .. }) if *variant == wanted) {
            items.push(Item::Collapsed { key: message.id, variant: wanted, items: Vec::new() });
            previous = None;
        }
        if is_new_message_group(previous.map(|message| &**message), message) {
            group_id = Some(message.id);
        }
        previous = Some(message);
        let item = ChannelStreamItem::of_message(message.clone(), group_id.unwrap_or(message.id));
        if let Some(Item::Collapsed { items, .. }) = items.last_mut() {
            items.push(item);
        }
    }
    items
}

fn detached_message_behavior() -> MessageBehaviorOverrides {
    MessageBehaviorOverrides {
        is_editing: Some(false),
        is_replying: Some(false),
        is_highlight: Some(false),
        disable_context_menu_tracking: true,
        ..Default::default()
    }
}

#[component]
pub fn SearchResultMessageList(
    channel: Rc<Channel>,
    messages: Rc<Vec<Rc<Message>>>,
    draw: Option<Callback<(Rc<Message>, Node), Node>>,
    wrap: Option<Callback<(Rc<Message>, usize, bool, Node), Node>>,
    actions: Option<Callback<Rc<Message>, Node>>,
    group_class_name: Option<Str>,
    actions_class_name: Option<Str>,
    /// Shown in a list beside the channel's own: neither edited nor answered here.
    detached: bool,
) -> Node {
    let behavior = move || if detached { detached_message_behavior() } else { MessageBehaviorOverrides::default() };
    let revealed = use_state(Vec::<Id>::new);
    let visibility = CollapsedMessageVisibility {
        is_message_revealed: use_callback((messages.clone(), revealed.get()), with!((messages) move |message: Rc<Message>| {
            let key = get_collapsed_message_group_key(messages.iter(), message.id, true);
            key.is_some_and(|key| revealed.with(|open| open.contains(&key)))
        })),
    };
    let wrap = use_memo(wrap.clone(), move || {
        let wrap = wrap?;
        Some(Callback::new(move |shown: MessageGroupRenderWrapper| {
            wrap.call((shown.message, shown.index, shown.is_group_start, shown.children))
        }))
    });
    let nodes: Vec<Node> = build_items(&messages)
        .into_iter()
        .map(|item| match item {
            Item::Message(message) => {
                let shown = jsx! {
                    <ChannelMessage message={message.clone()} channel={&channel} previewContext={MessagePreviewContext::ListPopout}
                        behaviorOverrides={behavior()} />
                };
                Node::keyed_fragment(Some(message.id.to_string().into()), vec![match &draw {
                    Some(draw) => draw.call((message, shown)),
                    None => shown,
                }])
            }
            Item::Collapsed { key, variant, items } => {
                let on_reveal = move |message: Option<Id>| {
                    revealed.update(|open| {
                        open.retain(|known| *known != key);
                        open.extend(message.map(|_| key));
                    });
                };
                jsx! {
                    <BlockedMessageGroups key={format!("{variant:?}-{key}")} channel={&channel} messageGroups={items}
                        revealed={revealed.with(|open| open.contains(&key))} messageGroupSpacing={8.0} onReveal={on_reveal}
                        variant={variant} className={group_class_name.clone()} messagePreviewContext={MessagePreviewContext::ListPopout}
                        messageBehaviorOverrides={behavior()} messageActionsClassName={actions_class_name.clone()}
                        renderMessageActions={actions.clone()} renderMessageWrapper={wrap.clone()} />
                }
            }
        })
        .collect();
    COLLAPSED_MESSAGE_VISIBILITY.provide(Some(visibility), jsx! { <>{nodes}</> })
}

pub fn draw(shown: SearchResultMessages) -> Node {
    let SearchResultMessages { channel, messages, draw, wrap, actions, group_class_name, actions_class_name } = shown;
    // Another search begins with everything folded.
    let key = format!("{:p}", Rc::as_ptr(&messages));
    jsx! {
        <SearchResultMessageList key={key} channel={channel} messages={messages} draw={draw} wrap={wrap} actions={actions}
            groupClassName={group_class_name} actionsClassName={actions_class_name} detached />
    }
}
