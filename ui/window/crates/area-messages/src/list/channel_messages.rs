// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessages.tsx

mod bars;
mod list_focus;
mod snapshot;

use super::channel_message_stream::{render_channel_stream, ChannelStreamView};
use super::channel_welcome_section::ChannelWelcomeSection;
use super::message_stores::{Stores, Window};
use super::new_message_announcer::NewMessageAnnouncer;
use super::new_messages_bar::NewMessagesBar;
use super::placeholder_specs::{remember_viewport_height, use_message_list_placeholder_specs, PlaceholderSpecs};
use super::scroll_filler_skeleton::ScrollFillerSkeleton;
use super::use_message_list_keyboard_navigation::{use_message_list_keyboard_navigation, MessageListKeyboardNavigation};
use crate::row::{
    create_channel_stream, get_collapsed_group_version, get_collapsed_message_group_key, CollapsedMessageVisibility,
    StreamJump, StreamOptions, COLLAPSED_MESSAGE_VISIBILITY,
};
use bars::{JumpToPresentBar, LoadErrorBar};
use base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
use base::{tr, Id};
use css::ChannelMessages as styles;
use list_focus::{use_list_focus, ListFocus};
use shared::messaging::use_message_selection_copy::message_selection_copy;
use shared::messaging::use_near_viewport::NEAR_VIEWPORT_SURFACE;
use snapshot::{check_permissions, Snapshot};
use state::channel::channel_utils;
use state::component_bus::{self, FocusTextarea};
use state::messaging::channel_messages::ChannelMessages as LoadedMessages;
use state::messaging::channel_messages_load_state_machine::{
    resolve_channel_messages_window_status, select_channel_messages_filler_visible, select_channel_messages_spacer_height,
    select_channel_messages_window_bar, ChannelMessagesWindowBar, ChannelMessagesWindowInput, ChannelMessagesWindowPhase,
};
use state::messaging::message_commands::{self, FetchMessagesOptions, JumpToMessageOptions};
use state::read_state::auto_ack_predicate::{should_auto_ack, AutoAckConditions};
use state::read_state::read_state_commands;
use state::slots::{self, UploadManager};
use state::{
    active_composer, advanced_settings, initialization, messaging_messages, navigation, permission, read_states,
    selected_channel, Channel, Message,
};
use std::rc::Rc;
use ui::commands::modal_commands::has_modal_open;
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::FocusRingScope;
use ui_base::scroll_manager::message_node_selectors::find_message_element;
use ui_base::scroll_manager::is_channel_start_jump_target;
use ui_base::scroll_manager::{use_scroll_manager, ScrollChannel, ScrollManager, ScrollManagerProps};
use ui_base::scroller::{Scrollbar, Scroller};
use view::prelude::*;

const HIGHLIGHT_MS: i32 = 2000;

/// The column with the messages of a channel: `<ChannelMessages key={channel.id} channel={channel} />`.
/// `allow_auto_ack`: reading them to the end marks the channel as read.
#[component]
pub fn ChannelMessages(channel: Rc<Channel>, #[default(true)] allow_auto_ack: bool) -> Node {
    let generation = messaging_messages().cache_generation();
    let key = format!("{generation}:{}", channel.id);
    jsx! { <CachedMessages key={key} channel={channel} allowAutoAck={allow_auto_ack} /> }
}

/// `onScrollToPresent`
fn scroll_to_present(manager: ScrollManager, channel_id: Id) {
    if messaging_messages().get_messages(channel_id).has_more_after {
        message_commands::jump_to_live_edge(channel_id, Some(MAX_MESSAGES_PER_CHANNEL));
    } else {
        manager.scroll_set_to_bottom(false);
    }
}

fn scroll_to_present_and_ack(manager: ScrollManager, channel_id: Id) {
    let has_divider = read_states().get_visual_unread_message_id(channel_id).is_some();
    scroll_to_present(manager, channel_id);
    if has_divider {
        read_state_commands::clear_sticky_unread(channel_id);
    }
    if read_states().has_unread(channel_id) {
        read_state_commands::ack(channel_id, true, false);
    }
}

/// What others ask of the column over the component bus.
fn use_requests(manager: ScrollManager, focus: ListFocus) {
    let id = focus.channel_id;
    use_effect((), move || {
        let sent = component_bus::MESSAGE_SENT.subscribe(move |channel| {
            let is_wanted = channel == id && accessibility().scroll_to_bottom_on_message_send();
            if is_wanted && !messaging_messages().get_messages(id).has_more_after {
                view::next_frame(move || manager.scroll_set_to_bottom(false));
            }
        });
        let force_present = component_bus::FORCE_JUMP_TO_PRESENT.subscribe(move |channel| {
            if channel == id {
                message_commands::jump_to_live_edge(id, Some(MAX_MESSAGES_PER_CHANNEL));
            }
        });
        let escape = component_bus::ESCAPE_PRESSED.subscribe(move |channel| {
            if channel == id && !manager.jump_return_to_origin() {
                scroll_to_present_and_ack(manager, id);
            }
        });
        let page = move |down: bool| {
            let turn = |animate| if down { manager.page_forward(animate) } else { manager.page_backward(animate) };
            if focus.contains_focus() {
                turn(false);
                view::next_frame(move || {
                    focus.focus_visible(down);
                });
            } else if active_composer().accepts(id) {
                turn(true);
            }
        };
        let up = component_bus::SCROLL_PAGE_UP.subscribe(move |()| page(false));
        let down = component_bus::SCROLL_PAGE_DOWN.subscribe(move |()| page(true));
        let resized = component_bus::LAYOUT_RESIZED.subscribe(move |channel| {
            if channel.is_none_or(|channel| channel == id) {
                manager.handle_resized();
            }
        });
        let bottommost = component_bus::FOCUS_BOTTOMMOST_MESSAGE.subscribe(move |channel| {
            if channel == id {
                focus.focus_visible(true);
            }
        });
        let reveal = component_bus::MESSAGE_REVEAL.subscribe(move |(channel, message)| {
            if channel != id {
                return;
            }
            view::next_frame(move || {
                let viewport = manager.viewport();
                if let Some(node) = viewport.and_then(|viewport| find_message_element(&viewport, id, message)) {
                    focus.reveal_node(&node);
                }
            });
        });
        move || drop((sent, force_present, escape, up, down, resized, bottommost, reveal))
    });
}

/// Lights a message up for a while after a jump to it. Answers what the scroll manager calls, and the message.
fn use_jump_highlight() -> (Callback<(Option<Id>, u32)>, State<Option<Id>>) {
    let highlighted = use_state(|| None::<Id>);
    let timer = use_ref(|| None::<Timer>);
    let last_ticket = use_ref(|| None::<u32>);
    let handle = use_callback((), move |(target, ticket): (Option<Id>, u32)| {
        if last_ticket.replace(Some(ticket)) == Some(ticket) {
            return;
        }
        drop(timer.take());
        highlighted.set(target);
        if target.is_none() {
            return;
        }
        timer.set(Some(Timer::after(HIGHLIGHT_MS, move || {
            ui_base::utils::later(timer.take());
            if highlighted.get() == target {
                highlighted.set(None);
            }
        })));
    });
    use_effect((), move || move || drop(timer.take()));
    (handle, highlighted)
}

/// Loads the messages when nobody else did.
fn use_recovery_fetch(id: Id, needs_page: bool, version: u32) {
    let is_connected = host::gateway::connection().connected.get();
    let is_open = selected_channel().current_channel_id() == Some(id) || navigation().thread_id() == Some(id);
    let is_fetching = use_ref(|| false);
    use_effect((is_connected, is_open, needs_page, version), move || {
        if !needs_page || !is_connected || !is_open {
            is_fetching.set(false);
            return;
        }
        if is_fetching.replace(true) {
            return;
        }
        let fetched =
            message_commands::fetch_messages(id, None, None, MAX_MESSAGES_PER_CHANNEL, None, FetchMessagesOptions::default());
        view::spawn(async move {
            let _ = fetched.wait().await;
            is_fetching.set(false);
        });
    });
}

fn use_navigation(manager: ScrollManager, focus: ListFocus, messages: &LoadedMessages) {
    let id = focus.channel_id;
    let focus_textarea = move |enter_keyboard_mode| {
        component_bus::FOCUS_TEXTAREA.dispatch(FocusTextarea { channel: Some(id), enter_keyboard_mode });
    };
    use_message_list_keyboard_navigation(MessageListKeyboardNavigation {
        container: Some(manager.scroller()),
        channel_id: Some(id),
        on_focus_message: Some(Callback::new(move |message| manager.focus_message(message))),
        on_load_more: Some(Callback::new(move |after| manager.load_more_for_keyboard_navigation(after))),
        has_more_before: messages.has_more_before,
        has_more_after: messages.has_more_after,
        is_loading_more: messages.loading_more,
        on_escape: Some(Callback::new(move |()| {
            if !manager.jump_return_to_origin() {
                manager.jump_cancel();
                focus_textarea(false);
            }
        })),
        on_navigate_past_newest: Some(Callback::new(move |()| focus_textarea(true))),
        on_jump_to_newest: Some(Callback::new(move |()| {
            focus.focus_newest_after_jump();
            message_commands::jump_to_live_edge(id, Some(MAX_MESSAGES_PER_CHANNEL));
        })),
        allow_when_inactive: true,
        enter_message_actions: true,
    });
}

/// The message a jump goes to, lit up before the scroll manager says so.
fn immediate_highlight(messages: &Rc<LoadedMessages>) -> Option<Id> {
    let destination = messages.jump_destination_id;
    let is_wanted = messages.ready && messages.has_jumped && messages.jump_highlight;
    destination.filter(|_| is_wanted && !is_channel_start_jump_target(&Window(messages.clone()), destination))
}

#[component]
fn CachedMessages(channel: Rc<Channel>, allow_auto_ack: bool) -> Node {
    let id = channel.id;
    let shown = use_computed(id, move || Snapshot::read(id));
    let messages = shown.messages.clone();
    let is_at_bottom = use_state(|| false);
    let container = use_ref(|| None::<HtmlElement>);
    let view_is_stale = initialization().is_stale();
    let compact_avatars_visible = accessibility().show_user_avatars_in_compact_mode();
    let specs = use_message_list_placeholder_specs(
        id,
        shown.message_display_compact,
        compact_avatars_visible,
        shown.message_group_spacing,
    );
    let status = resolve_channel_messages_window_status(ChannelMessagesWindowInput {
        ready: messages.ready,
        loading: messages.loading_more,
        failed: messages.error,
        message_count: messages.length(),
        has_more_before: messages.has_more_before,
        has_more_after: messages.has_more_after,
    });
    let media_viewer_is_open = slots::MEDIA_VIEWER_IS_OPEN.is_filled() && slots::MEDIA_VIEWER_IS_OPEN.call(());
    let can_auto_ack = should_auto_ack(AutoAckConditions {
        channel_active: allow_auto_ack,
        window_focused: slots::WINDOW_IS_FOCUSED.is_filled() && slots::WINDOW_IS_FOCUSED.call(()),
        at_bottom: true,
        text_chat_visible: true,
        manual_ack: shown.acked_manually,
        blocking_modal_open: has_modal_open() || media_viewer_is_open,
    });
    let (handle_jump_highlight, highlighted) = use_jump_highlight();
    let manager = use_scroll_manager(ScrollManagerProps {
        messages: Rc::new(Window(messages.clone())),
        stores: Rc::new(Stores),
        channel: ScrollChannel { id, guild_id: channel.guild_id, kind: channel.kind },
        has_pending_unreads: shown.visual_unread_message_id.is_some(),
        focus_anchor_id: None,
        unloaded_spacer_height: select_channel_messages_spacer_height(&status, specs.total_height),
        allow_history_fetch: true,
        on_pinned_to_bottom: use_callback((), move |pinned| is_at_bottom.set(pinned)),
        extra_list_padding: 48.0,
        handle_jump_highlight,
    });
    let surface = use_callback((), move |()| manager.viewport().map(Into::into));
    use_effect((), move || {
        LoadedMessages::retain_channel(id);
        move || LoadedMessages::release_retained_channel(id)
    });
    let focus = use_list_focus(manager, id);
    use_requests(manager, focus);
    let is_editing = shown.editing_message_id.is_some();
    use_effect(shown.editing_message_id, move || if is_editing { manager.edit_enter() } else { manager.edit_exit() });
    use_recovery_fetch(id, status.needs_page, messages.version);
    use_navigation(manager, focus, &messages);
    let (ready, loading_more, has_more_after) = (messages.ready, messages.loading_more, messages.has_more_after);
    use_effect((messages.version, ready, loading_more), move || {
        if ready && !loading_more {
            focus.after_messages_changed(has_more_after);
        }
    });
    let at_bottom = is_at_bottom.get();
    use_effect((view_is_stale, can_auto_ack, at_bottom, ready, loading_more), move || {
        let is_read = !view_is_stale && can_auto_ack && at_bottom && ready && !loading_more;
        if is_read && read_states().has_unread(id) {
            read_state_commands::ack_with_sticky_unread(id);
        }
    });
    use_effect((), move || {
        move || {
            if read_states().get_if_exists(id).is_some_and(|state| state.acked_manually.get()) {
                read_state_commands::clear_manual_ack(id);
            }
            read_state_commands::clear_sticky_unread(id);
        }
    });

    let collapsed_group_version = get_collapsed_group_version();
    let identity = Rc::as_ptr(&messages) as usize;
    let options = StreamOptions {
        jump: StreamJump {
            destination_id: messages.jump_destination_id,
            highlight: messages.jump_highlight,
            ticket: Some(messages.jump_ticket),
        },
        oldest_unread_message_id: shown.visual_unread_message_id,
        treat_spam: true,
        hide_blocked: advanced_settings().hide_blocked_messages(),
    };
    let stream = use_memo(
        (channel.clone(), identity, messages.version, options, collapsed_group_version.clone()),
        with!((messages) move || Rc::new(create_channel_stream(messages.messages(), options))),
    );
    use_effect((ready, messages.version), with!((messages) move || {
        if messages.ready {
            view::spawn(async move { message_commands::ensure_members_for_messages(&messages.to_array()).await });
        }
    }));
    use_effect((ready, view_is_stale), move || {
        if ready && !view_is_stale && slots::CHANNEL_CONTENT_RENDERED.is_filled() {
            slots::CHANNEL_CONTENT_RENDERED.call(());
        }
    });
    let unblurred = messages.unblurred_message_id;
    let visibility = use_memo(
        (identity, unblurred, messages.version, collapsed_group_version),
        with!((messages) move || CollapsedMessageVisibility {
            is_message_revealed: Callback::new(move |message: Rc<Message>| {
                unblurred.is_some()
                    && message.channel_id == id
                    && get_collapsed_message_group_key(messages.messages(), message.id, true) == unblurred
            }),
        }),
    );
    let (can_chat, can_attach_files) =
        use_memo((channel.clone(), permission().version()), with!((channel) move || check_permissions(&channel)));
    let on_edit = use_callback((), move |node: HtmlElement| focus.on_message_edit(&node));
    let on_reveal = use_callback((), move |message| message_commands::reveal_message(id, message));
    let highlighted_message_id = immediate_highlight(&messages).or(highlighted.get());
    let (compact, spacing) = (shown.message_display_compact, shown.message_group_spacing);
    let stream_key = (Rc::as_ptr(&stream) as usize, channel.clone(), highlighted_message_id, compact, spacing, unblurred);
    let rows = use_memo(stream_key, with!((stream, channel) move || {
        let view = ChannelStreamView {
            highlighted_message_id,
            message_display_compact: compact,
            message_group_spacing: spacing,
            unblurred_message_id: unblurred,
            on_message_edit: Some(on_edit),
            on_reveal: Some(on_reveal),
            ..ChannelStreamView::new(channel)
        };
        Rc::new(render_channel_stream(&stream, &view))
    }));
    use_effect((compact, spacing, compact_avatars_visible, messages.version), move || {
        remember_viewport_height(container.get().as_ref());
    });

    let bottom_bar = match select_channel_messages_window_bar(&status, false) {
        ChannelMessagesWindowBar::Retry => jsx! {
            <LoadErrorBar loading={loading_more} onRetry={Callback::new(move |()| {
                let options = FetchMessagesOptions::default();
                message_commands::fetch_messages(id, None, None, MAX_MESSAGES_PER_CHANNEL, None, options);
            })} />
        },
        ChannelMessagesWindowBar::Present => jsx! {
            <JumpToPresentBar loadingMore={loading_more} landedAtLiveEdge={messages.landed_at_live_edge}
                onJumpToPresent={Callback::new(move |()| scroll_to_present(manager, id))} />
        },
        _ => Node::default(),
    };
    let unread_since = shown.oldest_unread_message_id.or(shown.ack_message_id);
    let has_new_messages = status.phase == ChannelMessagesWindowPhase::Stream && shown.unread_count > 0;
    let top_bar = has_new_messages.then(|| jsx! {
        <NewMessagesBar unreadCount={shown.unread_count} isEstimated={shown.is_estimated}
            oldestUnreadMessageTimestamp={unread_since.map_or(0.0, Id::timestamp)}
            onJumpToOldestUnread={Callback::new(move |()| {
                if let Some(message_id) = unread_since {
                    let options = JumpToMessageOptions { channel_id: id, message_id, ..JumpToMessageOptions::default() };
                    message_commands::jump_to_message(JumpToMessageOptions { flash: Some(true), ..options });
                }
            })}
            onJumpToNewMessages={Callback::new(move |()| scroll_to_present_and_ack(manager, id))} />
    });
    let label = if channel.is_private() {
        tr!("Messages with {recipient_name}", recipient_name = channel_utils::get_dm_display_name(&channel))
    } else {
        tr!("Messages in {channel_name}", channel_name = channel.name.clone().unwrap_or_default())
    };
    let someone_types = slots::PRESENTABLE_TYPING_USERS.is_filled() && !slots::PRESENTABLE_TYPING_USERS.call(id).is_empty();
    let composer_status_visible = someone_types || channel.rate_limit_per_user > 0;
    let is_shown = select_channel_messages_filler_visible(
        accessibility().use_reduced_motion(),
        manager.is_initialized(),
        messages.ready,
    );
    let is_filler_visible = status.older_page_available && is_shown;
    let content = Column {
        channel: channel.clone(),
        specs,
        rows,
        head_filler: is_filler_visible,
        older_available: status.older_page_available,
        tail_filler: status.newer_page_available,
        has_messages: messages.length() > 0,
    };
    let fade = if at_bottom { styles::bottomFadeStatusAtBottom } else { styles::bottomFadeStatusScrolled };
    jsx! {
        <div className={styles::messagesWrapper} data-flx="channel.messages.messages-wrapper">
            {slots::UPLOAD_MANAGER.call(UploadManager {
                channel: channel.clone(),
                can_attach_files,
                can_send_messages: can_chat,
            })}
            {top_bar}
            <div className={styles::scrollerContainer} ref={container} data-flx="channel.messages.scroller-container">
                <Scroller key={format!("scroller-{id}")} fade={false} scrollbar={Scrollbar::Regular}
                    handle={manager.scroller()} onScroll={manager.on_scroll()} onScrollIntent={manager.on_scroll_intent()}
                    onResize={manager.on_resize()} data-flx="channel.messages.scroller">
                    <div className={styles::scrollerContent} data-flx="channel.messages.scroller-content">
                        <div className={styles::scrollerInner} ref={focus.inner}
                            onCopy={message_selection_copy(move |message| messaging_messages().get_message(id, message))}
                            onFocus={move |event: FocusEvent| focus.on_focus(&event)}
                            onBlur={move |event: FocusEvent| focus.on_blur(&event)}
                            onKeyDown={move |event: KeyboardEvent| focus.on_key_down(&event)}
                            role="list" tabIndex={if focus.is_inside.get() { -1 } else { 0 }}
                            data-message-selection-root="true" aria-label={label}
                            aria-busy={loading_more.then_some("true")} data-flx="channel.messages.scroller-inner">
                            <FocusRingScope containerRef={focus.inner}>
                                {NEAR_VIEWPORT_SURFACE.provide(Some(surface),
                                    COLLAPSED_MESSAGE_VISIBILITY.provide(Some(visibility), content.draw()))}
                            </FocusRingScope>
                        </div>
                    </div>
                </Scroller>
                {composer_status_visible.then(|| jsx! {
                    <div className={cx![styles::bottomFade, fade]} aria-hidden="true" data-flx="channel.messages.bottom-fade" />
                })}
            </div>
            {bottom_bar}
            <NewMessageAnnouncer channel={channel} following={at_bottom} />
        </div>
    }
}

/// `scrollerInner`: the messages, and what stands above and below them.
struct Column {
    channel: Rc<Channel>,
    specs: PlaceholderSpecs,
    rows: Rc<Vec<Node>>,
    head_filler: bool,
    older_available: bool,
    tail_filler: bool,
    has_messages: bool,
}

impl Column {
    fn draw(self) -> Node {
        let filler = || jsx! { <ScrollFillerSkeleton specs={self.specs.clone()} /> };
        let spacer_follows_filler = self.tail_filler || (self.head_filler && self.rows.is_empty());
        jsx! {
            <>
                {self.head_filler.then(filler)}
                {(self.older_available && self.has_messages).then(|| jsx! {
                    <div className={styles::fillerBuffer} data-flx="channel.messages.filler-buffer" />
                })}
                {(!self.older_available).then(|| jsx! {
                    <div role="listitem" className={styles::welcomeListItem} data-flx="channel.messages.welcome-list-item">
                        <ChannelWelcomeSection channel={self.channel.clone()} />
                    </div>
                })}
                {self.rows.to_vec()}
                {self.tail_filler.then(filler)}
                <div className={cx![styles::scrollerSpacer, (spacer_follows_filler, styles::scrollerSpacerAfterFiller)]}
                    data-flx="channel.messages.scroller-spacer" />
            </>
        }
    }
}
