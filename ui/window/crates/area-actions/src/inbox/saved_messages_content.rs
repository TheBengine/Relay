// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/popouts/SavedMessagesContent.tsx

use super::saved_message_missing_card::SavedMessageMissingCard;
use super::{is_near_end, jump_to_message, InboxMessageHeader};
use base::{tr, Id};
use css::{InboxMessageHeader as header_styles, MessagePreview as preview_styles, SavedMessagesContent as styles};
use icons::{FlagCheckeredIcon, SparkleIcon, Weight, XIcon};
use shared::messaging::use_message_list_keyboard_navigation::{
    use_message_list_keyboard_navigation, MessageListKeyboardNavigation,
};
use shared::messaging::use_message_selection_copy::message_selection_copy_of;
use shared::messaging::use_near_viewport::NEAR_VIEWPORT_SURFACE;
use state::messaging::message_commands::ensure_members_for_messages;
use state::messaging::saved_message_commands;
use state::slots::{self, MessagePreview, PreviewPlace};
use state::{channels, saved_messages, Channel, Message};
use std::rc::Rc;
use ui::components::spinner::Spinner;
use ui::FocusRing;
use ui_base::scroller::{use_scroller, Scroller};
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

fn remove(message_id: Id) {
    view::spawn(async move {
        let _ = saved_message_commands::remove(message_id).await;
    });
}

fn missing(entry_id: Id) -> Node {
    jsx! { <SavedMessageMissingCard key={format!("lost-{entry_id}")} onRemove={Callback::new(move |()| remove(entry_id))} /> }
}

#[component]
fn SavedMessageCard(message: Rc<Message>, channel: Rc<Channel>) -> Node {
    let (channel_id, message_id) = (message.channel_id, message.id);
    let jump = Callback::new(move |()| jump_to_message(channel_id, message_id));
    let remove_action = jsx! {
        <Tooltip text={tr!("Remove bookmark")} position={TooltipPosition::Top} data-flx="messaging.saved-messages-content.tooltip">
            <FocusRing offset={-2} data-flx="messaging.saved-messages-content.focus-ring">
                <button type="button" className={header_styles::headerIconButton} onClick={move || remove(message_id)}
                    aria-label={tr!("Remove bookmark")} data-flx="messaging.saved-messages-content.button.remove">
                    <XIcon weight={Weight::Bold} className={header_styles::headerIcon}
                        data-flx="messaging.saved-messages-content.x-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    };
    jsx! {
        <div className={styles::messageCard} data-flx="messaging.saved-messages-content.message-card">
            <InboxMessageHeader channel={&channel} onClick={jump.clone()} rightActions={remove_action} />
            <div className={preview_styles::previewCard} data-message-id={message_id.to_string()} data-is-group-start="true"
                data-flx="messaging.saved-messages-content.div--5">
                {slots::MESSAGE_PREVIEW.call(MessagePreview { message, channel, place: PreviewPlace::Inbox(Some(jump.clone())) })}
                <div className={preview_styles::actionButtons} data-flx="messaging.saved-messages-content.div--6">
                    <FocusRing offset={-2} data-flx="messaging.saved-messages-content.focus-ring--2">
                        <button type="button" className={preview_styles::actionButton} onClick={move || jump.run()}
                            data-flx="messaging.saved-messages-content.button.jump-to-message">
                            {tr!("Jump")}
                        </button>
                    </FocusRing>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn SavedMessagesContent() -> Node {
    let store = saved_messages();
    let (messages, missing_messages) = (store.saved_messages(), store.missing_saved_messages());
    let (fetched, has_more, is_loading_more) = (store.fetched(), store.get_has_more(), store.get_is_loading_more());
    let scroller = use_scroller();
    use_effect(fetched, move || {
        if !fetched {
            view::spawn(async {
                let _ = saved_message_commands::fetch().await;
            });
        }
    });
    let ids: Vec<Id> = messages.iter().map(|message| message.id).collect();
    use_effect(ids, with!((messages) move || {
        if !messages.is_empty() {
            view::spawn(async move { ensure_members_for_messages(&messages).await });
        }
    }));
    use_message_list_keyboard_navigation(MessageListKeyboardNavigation { container: Some(scroller), ..Default::default() });
    let on_scroll = move |event: AnyEvent| {
        if has_more && !is_loading_more && is_near_end(&event) {
            view::spawn(async {
                let _ = saved_message_commands::load_more().await;
            });
        }
    };
    if !fetched {
        return jsx! {
            <div className={preview_styles::emptyState} data-flx="messaging.saved-messages-content.div"><Spinner /></div>
        };
    }
    if messages.is_empty() && missing_messages.is_empty() {
        return jsx! {
            <div className={preview_styles::emptyState} data-flx="messaging.saved-messages-content.div--2">
                <div className={preview_styles::emptyStateContent} data-flx="messaging.saved-messages-content.div--3">
                    <SparkleIcon className={preview_styles::emptyStateIcon} data-flx="messaging.saved-messages-content.sparkle-icon" />
                    <div className={preview_styles::emptyStateTextContainer} data-flx="messaging.saved-messages-content.div--4">
                        <h3 className={preview_styles::emptyStateTitle} data-flx="messaging.saved-messages-content.h3">
                            {tr!("No bookmarks")}
                        </h3>
                        <p className={preview_styles::emptyStateDescription} data-flx="messaging.saved-messages-content.p">
                            {tr!("Bookmark messages to save them for later.")}
                        </p>
                    </div>
                </div>
            </div>
        };
    }
    let card = |message: &Rc<Message>| match channels().get_channel(message.channel_id) {
        Some(channel) => jsx! { <SavedMessageCard key={message.id} message={message} channel={channel} /> },
        None => missing(message.id),
    };
    let list = jsx! {
        <Scroller key="saved-messages-scroller" className={styles::scroller} onScroll={on_scroll} handle={scroller}
            onCopy={message_selection_copy_of(&messages)} data-message-selection-root="true"
            data-flx="messaging.saved-messages-content.scroller">
            {missing_messages.iter().map(|entry| missing(entry.id)).collect::<Vec<_>>()}
            {messages.iter().map(card).collect::<Vec<_>>()}
            {is_loading_more.then(|| jsx! {
                <div className={preview_styles::loadingState} data-flx="messaging.saved-messages-content.div--10"><Spinner /></div>
            })}
            {(!has_more && !is_loading_more).then(|| jsx! {
                <div className={preview_styles::endState} data-flx="messaging.saved-messages-content.div--7">
                    <div className={preview_styles::endStateContent} data-flx="messaging.saved-messages-content.div--8">
                        <FlagCheckeredIcon className={preview_styles::endStateIcon}
                            data-flx="messaging.saved-messages-content.flag-checkered-icon" />
                        <div className={preview_styles::endStateTextContainer} data-flx="messaging.saved-messages-content.div--9">
                            <h3 className={preview_styles::endStateTitle} data-flx="messaging.saved-messages-content.h3--2">
                                {tr!("You're at the end")}
                            </h3>
                            <p className={preview_styles::endStateDescription} data-flx="messaging.saved-messages-content.p--2">
                                {tr!("That's all of them.")}
                            </p>
                        </div>
                    </div>
                </div>
            })}
        </Scroller>
    };
    NEAR_VIEWPORT_SURFACE.provide(Some(Callback::new(move |()| scroller.viewport().map(Into::into))), list)
}
