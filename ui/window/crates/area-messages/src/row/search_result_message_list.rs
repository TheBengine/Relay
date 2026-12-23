// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SearchResultMessageList.tsx

use super::message_grouping_utils::{get_collapsed_group_type, is_new_message_group, ChannelStreamItem, ChannelStreamType};
use super::message_view_context::MessagePreviewContext;
use super::{BlockedMessageGroups, CollapsedVariant};
use base::Id;
use state::slots::MessageResults;
use state::Message;
use std::rc::Rc;
use view::prelude::*;

enum Item {
    Message(Rc<Message>),
    Collapsed { kind: ChannelStreamType, key: Id, items: Vec<ChannelStreamItem> },
}

fn build_items(messages: &[Rc<Message>]) -> Vec<Item> {
    let mut items = Vec::new();
    let mut last: Option<(Rc<Message>, Id)> = None;
    for message in messages {
        let Some(collapsed) = get_collapsed_group_type(message, true) else {
            items.push(Item::Message(message.clone()));
            last = None;
            continue;
        };
        let open = match items.last_mut() {
            Some(Item::Collapsed { kind, items, .. }) if *kind == collapsed => Some(items),
            _ => None,
        };
        let previous = last.take().filter(|_| open.is_some());
        let group_id = match previous {
            Some((previous, group_id)) if !is_new_message_group(Some(&previous), message) => group_id,
            _ => message.id,
        };
        let row = ChannelStreamItem::of_message(message.clone(), group_id);
        match open {
            Some(open) => open.push(row),
            None => items.push(Item::Collapsed { kind: collapsed, key: message.id, items: vec![row] }),
        }
        last = Some((message.clone(), group_id));
    }
    items
}

#[component]
pub fn SearchResultMessageList(shown: MessageResults) -> Node {
    let MessageResults { channel, messages, revealed, on_reveal, render_message, collapsed_class_name } = shown;
    let draw = |item: Item| match item {
        Item::Message(message) => {
            let key = message.id.to_string();
            Node::keyed_fragment(Some(key.into()), vec![render_message.call(message)])
        },
        Item::Collapsed { kind, key, items } => {
            let (name, variant) = match kind {
                ChannelStreamType::MessageGroupSpammer => ("spammer", CollapsedVariant::Spammer),
                _ => ("blocked", CollapsedVariant::Blocked),
            };
            jsx! {
                <BlockedMessageGroups
                    key={format!("{name}-{key}")}
                    channel={channel.clone()}
                    messageGroups={items}
                    revealed={revealed.contains(&key)}
                    compact={false}
                    messageGroupSpacing={8.0}
                    onReveal={with!((on_reveal) move |opened: Option<Id>| on_reveal.call((key, opened.is_some())))}
                    variant={variant}
                    className={collapsed_class_name.clone()}
                    messagePreviewContext={MessagePreviewContext::ListPopout}
                />
            }
        }
    };
    jsx! { <>{build_items(&messages).into_iter().map(draw).collect::<Vec<_>>()}</> }
}
