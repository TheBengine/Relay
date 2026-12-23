// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadSystemMessages.tsx

use super::search_result_message_list::SearchResultMessageList;
use super::system_message::{system_message_data, SystemMessage, SystemMessageData, SystemMessageUsername};
use super::{ChannelDivider, ChannelMessage, MessagePreviewContext};
use base::constants::channel_constants::message_types;
use base::{tr, Id};
use css::{Message as message_styles, ThreadSystemMessages as styles};
use icons::{Icon, ThreadChannelIcon, TrashIcon, Weight};
use state::component_bus::THREAD_BROWSER_OPEN;
use state::messaging::message_references::{message_references, MessageReferenceState};
use state::slots::MessageResults;
use state::threads::thread_navigation::open_thread_from_event;
use state::{channel_threads, channels, Channel, Message};
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use view::prelude::*;

pub(super) fn thread_system_message(message: Rc<Message>) -> Node {
    if message.kind == message_types::THREAD_STARTER_MESSAGE {
        jsx! { <ThreadStarterMessage message={message} /> }
    } else {
        jsx! { <ThreadCreatedMessage message={message} /> }
    }
}

/// The mouse with Shift would select text.
fn prevent_shift_selection(event: MouseEvent) {
    if event.shift_key() {
        event.prevent_default();
    }
}

#[component]
fn ThreadCreatedMessage(message: Rc<Message>) -> Node {
    let thread_id = message.message_reference.as_ref().map(|reference| reference.channel_id);
    let thread = thread_id.and_then(|id| channel_threads().get_thread(id));
    let Some(SystemMessageData { author, guild, .. }) = system_message_data(&message) else { return Node::Empty };
    let thread_name = match &thread {
        Some(thread) => thread.name.clone().unwrap_or_default(),
        None => message.content.clone(),
    };
    let shown = match thread {
        Some(thread) => jsx! {
            <button type="button" className={message_styles::systemMessageLink} onMouseDown={prevent_shift_selection}
                onClick={move |event: MouseEvent| open_thread_from_event(&thread, event.shift_key())}
                data-flx="threads.thread-created-message.system-message-link.open">
                {thread_name}
            </button>
        },
        None => jsx! {
            <span className={styles::threadName} data-flx="threads.thread-created-message.thread-name">{thread_name}</span>
        },
    };
    let content = jsx! {
        <>
            <SystemMessageUsername author={author} guildId={guild} message={&message} />
            " "
            <span data-flx="threads.thread-created-message.started">{tr!("started a thread")}</span>
            " "
            {shown}
            <span data-flx="threads.thread-created-message.separator">". "</span>
            <button type="button" className={message_styles::systemMessageLink} onClick={|| THREAD_BROWSER_OPEN.dispatch(())}
                data-flx="threads.thread-created-message.system-message-link.see-all">
                {tr!("See all threads")}
            </button>
        </>
    };
    jsx! { <SystemMessage icon={ThreadChannelIcon::ICON} iconWeight={Weight::Fill} message={message} messageContent={content} /> }
}

/// The message a thread began with, and its channel.
fn shown_starter(message: &Message) -> Option<(Rc<Message>, Rc<Channel>)> {
    let reference = message.message_reference.as_ref()?;
    let parent = channels().get_channel(reference.channel_id)?;
    let resolution = match reference.message_id.cloned() {
        Some(id) => message_references().get_message_reference(reference.channel_id, id),
        None => MessageReferenceState::NotLoaded,
    };
    let starter = match resolution {
        MessageReferenceState::Loaded(starter) => Some(starter),
        MessageReferenceState::Deleted => None,
        MessageReferenceState::NotLoaded => message.referenced_message.clone(),
    };
    Some((starter?, parent))
}

pub(super) fn thread_starter_divider(message: Rc<Message>) -> Node {
    jsx! { <ThreadStarterDivider message={message} /> }
}

#[component]
fn ThreadStarterDivider(message: Rc<Message>) -> Node {
    if shown_starter(&message).is_none() {
        return Node::Empty;
    }
    jsx! { <ChannelDivider spacing={8.0} /> }
}

#[component]
fn ThreadStarterMessage(message: Rc<Message>) -> Node {
    let revealed = use_state(|| false);
    let Some((starter, parent)) = shown_starter(&message) else {
        return jsx! {
            <div className={styles::starterDeleted} data-flx="threads.thread-starter-message.starter-deleted">
                <Icon icon={TrashIcon::ICON} size={rem_from_px(16.0)} data-flx="threads.thread-starter-message.trash-icon" />
                <span data-flx="threads.thread-starter-message.text">{tr!("Original message was deleted.")}</span>
            </div>
        };
    };
    let shown = MessageResults {
        channel: parent.clone(),
        revealed: if revealed.get() { vec![starter.id] } else { Vec::new() },
        messages: vec![starter],
        on_reveal: Callback::new(move |(_, opened): (Id, bool)| revealed.set(opened)),
        render_message: Callback::new(move |message: Rc<Message>| jsx! {
            <ChannelMessage message={message} channel={&parent} previewContext={MessagePreviewContext::ListPopout} />
        }),
        collapsed_class_name: None,
        message_actions_class_name: None,
        render_message_actions: None,
    };
    jsx! {
        <div className={styles::starter} data-flx="threads.thread-starter-message.starter">
            <SearchResultMessageList list={shown} />
        </div>
    }
}
