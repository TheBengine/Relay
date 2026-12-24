// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/hooks/useSearchResultCollapsedGroups.ts

//! Found messages of one channel. Which folded groups are open is kept here, not by the search.

use super::channel_message::{ChannelMessage, MessageBehaviorOverrides};
use super::message_group::MessageGroupRenderWrapper;
use super::message_grouping_utils::get_collapsed_message_group_key;
use super::message_view_context::{CollapsedMessageVisibility, MessagePreviewContext, COLLAPSED_MESSAGE_VISIBILITY};
use super::search_result_message_list::SearchResultMessageList;
use base::Id;
use state::slots::{MessageResults, SearchResultMessages};
use state::Message;
use std::rc::Rc;
use view::prelude::*;

/// Shown in a list beside the channel's own: neither edited nor answered here.
const DETACHED: MessageBehaviorOverrides = MessageBehaviorOverrides {
    is_editing: Some(false),
    is_replying: Some(false),
    is_highlight: Some(false),
    disable_context_menu_tracking: true,
    message_group_spacing: None,
    message_display_compact: None,
    force_unknown_message_type: None,
    context_menu_open: false,
    disable_context_menu: false,
    disable_double_click: false,
};

#[component]
fn FoundMessages(shown: SearchResultMessages) -> Node {
    let SearchResultMessages { channel, messages, draw, wrap, actions, group_class_name, actions_class_name } = shown;
    let revealed = use_state(Vec::<Id>::new);
    let visibility = CollapsedMessageVisibility {
        is_message_revealed: use_callback((messages.clone(), revealed.get()), with!((messages) move |message: Rc<Message>| {
            let key = get_collapsed_message_group_key(messages.iter(), message.id, true);
            key.is_some_and(|key| revealed.with(|open| open.contains(&key)))
        })),
    };
    let wrapper = use_memo(wrap.clone(), move || {
        let wrap = wrap?;
        Some(Callback::new(move |shown: MessageGroupRenderWrapper| {
            wrap.call((shown.message, shown.index, shown.is_group_start, shown.children))
        }))
    });
    let render_message = with!((channel) move |message: Rc<Message>| {
        let shown = jsx! {
            <ChannelMessage message={message.clone()} channel={&channel} previewContext={MessagePreviewContext::ListPopout}
                behaviorOverrides={DETACHED} />
        };
        match &draw {
            Some(draw) => draw.call((message, shown)),
            None => shown,
        }
    });
    let list = MessageResults {
        channel,
        messages: messages.to_vec(),
        revealed: revealed.get(),
        on_reveal: Callback::new(move |(key, open): (Id, bool)| {
            revealed.update(|all| {
                all.retain(|known| *known != key);
                all.extend(open.then_some(key));
            });
        }),
        render_message: Callback::new(render_message),
        collapsed_class_name: group_class_name,
        message_actions_class_name: actions_class_name,
        render_message_actions: actions,
    };
    COLLAPSED_MESSAGE_VISIBILITY.provide(Some(visibility), jsx! {
        <SearchResultMessageList list={list} behavior={DETACHED} wrapper={wrapper} />
    })
}

pub fn draw(shown: SearchResultMessages) -> Node {
    // Another search begins with everything folded.
    let key = format!("{:p}", Rc::as_ptr(&shown.messages));
    jsx! { <FoundMessages key={key} shown={shown} /> }
}
