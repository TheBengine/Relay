// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/ChannelPinsContent.tsx

use base::perm::Permissions;
use base::{texts, tr, Id};
use css::MessagePreview as styles;
use icons::{FlagCheckeredIcon, SparkleIcon, Weight, XIcon};
use shared::messaging::message_navigator::go_to_message;
use shared::messaging::use_message_list_keyboard_navigation::{
    use_message_list_keyboard_navigation, MessageListKeyboardNavigation,
};
use shared::messaging::use_message_selection_copy::message_selection_copy_of;
use shared::messaging::use_near_viewport::NEAR_VIEWPORT_SURFACE;
use state::channel::channel_pins_commands;
use state::messaging::channel_textarea_focus_utils::focus_message_after_jump;
use state::messaging::message_commands::ensure_members_for_messages;
use state::permissions::permission_utils::format_permission_label;
use state::slots::{self, MessagePreview, MessageResults, PreviewPlace};
use state::{channel_pins, channels, initialization, permission, read_states, Channel, Message};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::spinner::Spinner;
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use ui::FocusRing;
use ui_base::scroller::{use_scroller, Scroller};
use view::prelude::*;

fn unpin(message: &Message) -> impl std::future::Future<Output = ()> + 'static {
    channel_pins_commands::unpin(message.channel_id, message.id)
}

fn listed(channel: Rc<Channel>, message: Rc<Message>, in_question: bool) -> Node {
    let place = if in_question { PreviewPlace::Question } else { PreviewPlace::List };
    slots::MESSAGE_PREVIEW.call(MessagePreview { channel, message, place })
}

/// Shift: without asking.
fn handle_unpin(message: &Rc<Message>, event: &MouseEvent) {
    if event.shift_key() {
        view::spawn(unpin(message));
        return;
    }
    let message = message.clone();
    modal_commands::push(move || {
        let shown = channels().get_channel(message.channel_id).map(|channel| listed(channel, message.clone(), true));
        jsx! {
            <ConfirmModal title={tr!(texts::UNPIN_MESSAGE)} description={tr!("Send this pin back in time?")}
                messagePreview={shown.unwrap_or(Node::Empty)} primaryText={tr!("Unpin it")}
                onPrimary={with!((message) move |_: bool| work(unpin(&message)))} />
        }
    });
}

fn pin_actions(message: Rc<Message>, can_unpin: bool, on_jump: Option<Callback>) -> Node {
    let (channel_id, id) = (message.channel_id, message.id);
    let jump = move || {
        go_to_message(channel_id, id, Default::default());
        if let Some(on_jump) = &on_jump {
            on_jump.run();
        }
        focus_message_after_jump(channel_id, id);
    };
    jsx! { <>
        <FocusRing offset={-2}>
            <button type="button" className={styles::actionButton} onClick={jump} data-flx="app.channel-pins-content.button.jump">
                {tr!(texts::JUMP)}
            </button>
        </FocusRing>
        {can_unpin.then(|| jsx! {
            <FocusRing offset={-2}>
                <button type="button" className={styles::actionIconButton}
                    onClick={move |event: MouseEvent| handle_unpin(&message, &event)}
                    aria-label={tr!(texts::UNPIN_MESSAGE)} data-flx="app.channel-pins-content.render-unpin-button.button.unpin">
                    <XIcon weight={Weight::Bold} className={styles::actionIcon}
                        data-flx="app.channel-pins-content.render-unpin-button.x-icon" />
                </button>
            </FocusRing>
        })}
    </> }
}

fn empty() -> Node {
    jsx! {
        <div className={styles::emptyState} data-flx="app.channel-pins-content.div--2">
            <div className={styles::emptyStateContent} data-flx="app.channel-pins-content.div--3">
                <SparkleIcon className={styles::emptyStateIcon} data-flx="app.channel-pins-content.sparkle-icon" />
                <div className={styles::emptyStateTextContainer} data-flx="app.channel-pins-content.div--4">
                    <h3 className={styles::emptyStateTitle} data-flx="app.channel-pins-content.h3">{tr!("No pinned messages")}</h3>
                    <p className={styles::emptyStateDescription} data-flx="app.channel-pins-content.p">
                        {tr!("Pinned messages show up here.")}
                    </p>
                </div>
            </div>
        </div>
    }
}

fn end(is_community: bool) -> Node {
    let description = if is_community {
        let label = format_permission_label(Permissions::PIN_MESSAGES, false);
        tr!("Members with \"{pinMessagesPermissionLabel}\" can pin messages for everyone.", pinMessagesPermissionLabel = label)
    } else {
        tr!("Pin messages here for everyone to see.")
    };
    jsx! {
        <div className={styles::endState} data-flx="app.channel-pins-content.div--9">
            <div className={styles::endStateContent} data-flx="app.channel-pins-content.div--10">
                <FlagCheckeredIcon className={styles::endStateIcon} data-flx="app.channel-pins-content.flag-checkered-icon" />
                <div className={styles::endStateTextContainer} data-flx="app.channel-pins-content.div--11">
                    <h3 className={styles::endStateTitle} data-flx="app.channel-pins-content.h3--2">{tr!("You're at the end")}</h3>
                    <p className={styles::endStateDescription} data-flx="app.channel-pins-content.p--2">{description}</p>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn ChannelPinsContent(channel: Rc<Channel>, on_jump: Option<Callback>) -> Node {
    let id = channel.id;
    let fetched = channel_pins().is_fetched(id);
    let has_more = channel_pins().get_has_more(id);
    let is_loading = channel_pins().get_is_loading(id);
    let messages: Vec<Rc<Message>> = channel_pins().get_pins(id).iter().map(|pin| pin.message.clone()).collect();
    let can_unpin = channel.is_dm() || channel.is_group_dm() || permission().can(Permissions::PIN_MESSAGES, &*channel);
    let scroller = use_scroller();
    let surface = use_callback((), move |()| scroller.viewport().map(web::Element::from));
    let revealed = use_state(Vec::<Id>::new);
    use_effect((fetched, is_loading, id), move || {
        if !fetched && !is_loading {
            view::spawn(async move {
                channel_pins_commands::fetch(id).await;
            });
        }
    });
    let is_stale = initialization().is_stale();
    use_effect((id, read_states().get_last_pin_timestamp(id), is_stale), move || {
        if !is_stale {
            read_states().ack_pins(id);
        }
    });
    use_effect(messages.clone(), with!((messages) move || {
        if !messages.is_empty() {
            view::spawn(async move { ensure_members_for_messages(&messages).await });
        }
    }));
    use_message_list_keyboard_navigation(MessageListKeyboardNavigation { container: Some(scroller), ..Default::default() });
    if !fetched {
        return jsx! {
            <div className={styles::emptyState} data-flx="app.channel-pins-content.div"><Spinner /></div>
        };
    }
    if messages.is_empty() {
        return empty();
    }
    let handle_scroll = move |_| {
        let Some(target) = scroller.viewport() else { return };
        let seen = dom::scroll_top(&target) + f64::from(target.offset_height());
        if seen / f64::from(target.scroll_height()) > 0.8 && has_more && !is_loading {
            view::spawn(async move {
                channel_pins_commands::load_more(id).await;
            });
        }
    };
    let actions = Callback::new(move |message: Rc<Message>| pin_actions(message, can_unpin, on_jump.clone()));
    let is_community = channel.guild_id.is_some();
    let render_pin = with!((channel, actions) move |message: Rc<Message>| {
        let known = channels().get_channel(message.channel_id);
        let Some(of) = known.or_else(|| (message.channel_id == channel.id).then(|| channel.clone())) else { return Node::Empty };
        jsx! {
            <div key={message.id} className={styles::previewCard} data-message-id={message.id.to_string()} data-is-group-start="true"
                data-flx="app.channel-pins-content.div--6">
                {listed(of, message.clone(), false)}
                <div className={styles::actionButtons} data-flx="app.channel-pins-content.div--7">{actions.call(message)}</div>
            </div>
        }
    });
    let list = slots::MESSAGE_RESULTS.call(MessageResults {
        channel,
        messages: messages.clone(),
        revealed: revealed.get(),
        on_reveal: Callback::new(move |(key, open): (Id, bool)| {
            revealed.update(|all| {
                all.retain(|one| *one != key);
                all.extend(open.then_some(key));
            });
        }),
        render_message: Callback::new(render_pin),
        collapsed_class_name: Some(cx![styles::previewCard, styles::collapsedGroup]),
        message_actions_class_name: Some(styles::actionButtons.into()),
        render_message_actions: Some(actions),
    });
    NEAR_VIEWPORT_SURFACE.provide(Some(surface), jsx! {
        <Scroller key="channel-pins-scroller" className={styles::scroller} onScroll={Callback::new(handle_scroll)} handle={scroller}
            onCopy={message_selection_copy_of(&messages)} data-message-selection-root="true"
            data-flx="app.channel-pins-content.scroller">
            {list}
            {is_loading.then(|| jsx! {
                <div className={styles::loadingState} data-flx="app.channel-pins-content.div--8"><Spinner /></div>
            })}
            {(!has_more).then(|| end(is_community))}
        </Scroller>
    })
}
