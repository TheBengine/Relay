// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageActionBar.tsx

use super::message_action_bar_shift_key::use_shift_key;
use super::message_action_utils::*;
use super::message_context_menu::MessageContextMenu;
use super::quick_reaction_store::use_quick_reaction_emojis;
use base::constants::channel_constants::{channel_types, message_states};
use base::{tr, Str};
use css::MessageActionBar as styles;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::component_bus::EMOJI_PICKER_OPEN;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::skin_tone_utils::get_emoji_display_data;
use crate::reactions::reaction_utils::{get_emoji_name_with_colons, to_reaction_emoji};
use state::slots::{self, ChannelIcon, EmojiPick};
use state::{Channel, Message};
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::action_menu::context_menu_icons::*;
use ui::commands::context_menu_commands;
use ui::state::context_menu::{context_menu, ContextMenuConfig};
use ui_base::focus_ring::FocusRing;
use ui_base::floating::Placement;
use ui_base::popover::{Popout, PopoutAnimation, PopoutDefinition, PopoutRender};
use ui_base::scroll_manager::message_node_selectors::enclosing_message_return_focus;
use ui_base::state::{keyboard_mode, popouts};
use ui_base::tooltip::Tooltip;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// `rest`: what a popout around it gives, of which the click and the element count.
#[component]
fn MessageActionBarButton(
    label: Str,
    icon: Node,
    on_press: Option<Callback<MouseEvent>>,
    on_press_start: Option<Callback<PointerEvent>>,
    danger: bool,
    is_active: bool,
    hidden: bool,
    data_action: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let given = rest.every_handler("click");
    let click = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        if let Some(on_press) = &on_press {
            on_press.call(event.clone());
        }
        if let Some(given) = &given {
            given.call(event.fired());
        }
    };
    let pointer_down = move |event: PointerEvent| {
        if let Some(on_press_start) = &on_press_start {
            on_press_start.call(event);
        }
    };
    let element = rest.get("ref").map_or_else(Attrs::new, |refs| Attrs::new().set("ref", refs.clone()));
    jsx! {
        <Tooltip text={&label}>
            <FocusRing data-flx="channel.message-action-bar.message-action-bar-button.focus-ring">
                <button type="button" {..element} aria-label={&label} hidden={hidden} onClick={click} onPointerDownCapture={pointer_down}
                    className={cx![styles::button, (danger, styles::danger), (is_active, styles::active)]} data-action={data_action}
                    data-flx="channel.message-action-bar.message-action-bar-button.button.click">
                    <div className={styles::actionBarIcon} data-flx="channel.message-action-bar.message-action-bar-button.action-bar-icon">
                        {icon}
                    </div>
                </button>
            </FocusRing>
        </Tooltip>
    }
}

#[component]
fn QuickReactionButton(emoji: Rc<FlatEmoji>, hidden: bool, on_react: Callback<Rc<FlatEmoji>>) -> Node {
    let is_hovered = use_state(|| false);
    let shows_animated = use_should_animate(ShouldAnimateKind::Emoji, emoji.animated, is_hovered.get(), false);
    let hover = |starts: bool| {
        let is_animated = emoji.animated;
        move || {
            if is_animated {
                is_hovered.set(starts);
            }
        }
    };
    let name = get_emoji_name_with_colons(&to_reaction_emoji(&emoji));
    let src = match emoji.id {
        Some(id) => build_custom_emoji_url(id, shows_animated, None),
        None => get_emoji_display_data(&emoji).url.unwrap_or_default(),
    };
    let tooltip = with!((name) move || jsx! {
        <div className={styles::tooltipContent} data-flx="channel.message-action-bar.tooltip-content.tooltip-content">
            <span data-flx="channel.message-action-bar.tooltip-content.span">{&name}</span>
            <span className={styles::tooltipHint} data-flx="channel.message-action-bar.tooltip-content.tooltip-hint">
                {tr!("Click to react")}
            </span>
        </div>
    });
    let click = with!((emoji) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        on_react.call(emoji.clone());
    });
    jsx! {
        <Tooltip text={tooltip}>
            <FocusRing data-flx="channel.message-action-bar.focus-ring">
                <button type="button" aria-label={tr!("React with {emojiShortcode}", emojiShortcode = name)} hidden={hidden} onClick={click}
                    onMouseEnter={hover(true)} onMouseLeave={hover(false)} onFocus={hover(true)} onBlur={hover(false)}
                    className={styles::button} data-flx="channel.message-action-bar.button.click">
                    <img src={src} alt={&emoji.name} aria-hidden={true} className={styles::emojiImage}
                        data-flx="channel.message-action-bar.emoji-image" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}

fn is_menu_of(button: Ref<Option<HtmlElement>>) -> bool {
    let target = untracked(|| context_menu().current()).and_then(|menu| menu.target);
    target.is_some() && target == button.get()
}

pub fn create_thread_icon(size: u32) -> Node {
    slots::CHANNEL_ICON.call(ChannelIcon {
        channel: None,
        kind: channel_types::PUBLIC_THREAD,
        class_name: "".into(),
        data_flx: "ui.action-menu.context-menu-icons.create-thread-icon.chats-icon".into(),
        size: Some(rem_from_px(size)),
    })
}

#[component]
fn MessageActionBarCore(
    message: Rc<Message>,
    handle_delete: Callback<bool>,
    permissions: MessagePermissions,
    is_active: bool,
    on_popout_toggle: Callback<bool>,
) -> Node {
    let picker_open = use_state(|| false);
    let picker_is_open = use_ref(|| false);
    let more_button = use_ref(|| None::<HtmlElement>);
    let picker_button = use_ref(|| None::<HtmlElement>);
    let bar = use_ref(|| None::<HtmlElement>);
    let return_focus = use_memo((), || {
        ElementRef::from(enclosing_message_return_focus(move || bar.get().map(Into::into)))
    });
    let keep_open_on_next_menu_close = use_ref(|| false);
    let more_menu_open = use_context_menu_hover_state(more_button, true);
    let settings = accessibility();
    let (shows_bar, shows_quick) = (settings.show_message_action_bar(), settings.show_message_action_bar_quick_reactions());
    let only_more = settings.show_message_action_bar_only_more_button();
    let uses_keyboard = keyboard_mode().enabled();
    let listens = settings.show_message_action_bar_shift_expand() && shows_bar && !only_more && !uses_keyboard;
    let shows_all = use_shift_key(listens);
    let channel = permissions.channel.clone();
    let may = &permissions;
    let is_sent = message.state == message_states::SENT;
    let shows_edit = message.is_user_message() && message.message_snapshots.is_none() && may.can_edit_message;
    let can_forward = message.is_user_message() && !message.is_client_system_message();
    let can_reply = can_forward && may.can_send_messages;
    let emojis = use_quick_reaction_emojis(Some(&channel), 3, may.can_add_reactions && shows_quick && is_sent);

    use_effect((is_active, uses_keyboard), move || {
        if is_active || uses_keyboard {
            return;
        }
        let focused = dom::document().active_element().and_then(|active| active.dyn_into::<HtmlElement>().ok());
        let is_inside = |focused: &HtmlElement| bar.get().is_some_and(|bar| bar.contains(Some(focused)));
        if let Some(focused) = focused.filter(|focused| is_inside(focused) && !focused.matches(":focus-visible").unwrap_or(false)) {
            let _ = focused.blur();
        }
    });
    let toggle_picker = use_latest(with!((on_popout_toggle) move |open: bool| {
        picker_is_open.set(open);
        picker_open.set(open);
        on_popout_toggle.call(open);
        if !open && !uses_keyboard {
            view::next_frame(move || {
                if let Some(button) = picker_button.get() {
                    let _ = button.blur();
                }
            });
        }
    }));
    use_effect((picker_open.get(), on_popout_toggle.clone()), with!((on_popout_toggle) move || {
        let was_open = picker_open.get();
        move || {
            if was_open {
                on_popout_toggle.call(false);
            }
        }
    }));
    let react = use_callback(message.clone(), with!((message) move |emoji: Rc<FlatEmoji>| untracked(|| toggle_reaction(&message, &emoji))));
    let picker = with!((message, react) move |PopoutRender { on_close, .. }| {
        let select = with!((react) move |(emoji, _): (Rc<FlatEmoji>, bool)| {
            react.call(emoji);
            true
        });
        slots::EMOJI_PICKER.call(EmojiPick {
            channel: Some(message.channel_id),
            as_reaction: true,
            on_select: Callback::new(select),
            on_close,
        })
    });
    use_effect(message.clone(), with!((message, picker, toggle_picker, return_focus) move || {
        EMOJI_PICKER_OPEN.subscribe(move |id| {
            let Some(target) = picker_button.get().filter(|_| id == message.id) else { return };
            popouts().open(PopoutDefinition {
                return_focus_ref: Some(return_focus.clone()),
                should_auto_update: false,
                animation_type: PopoutAnimation::None,
                on_open: Some(Callback::new(with!((toggle_picker) move |()| toggle_picker.call(true)))),
                on_close: Some(Callback::new(with!((toggle_picker) move |()| toggle_picker.call(false)))),
                ..PopoutDefinition::new(format!("emoji_picker-{id}"), Placement::LEFT_START, &target, picker.clone())
            });
        })
    }));
    use_effect((more_menu_open, shows_all), move || {
        if shows_all && more_menu_open && is_menu_of(more_button) {
            context_menu_commands::close();
        }
    });

    let more_pressed = with!((on_popout_toggle) move |event: PointerEvent| {
        if is_menu_of(more_button) {
            event.stop_propagation();
            event.prevent_default();
            context_menu_commands::close();
            on_popout_toggle.call(false);
        }
    });
    let open_menu = with!((message, channel, handle_delete, on_popout_toggle) move |event: MouseEvent| {
        if !shows_bar || shows_all || is_menu_of(more_button) {
            return;
        }
        on_popout_toggle.call(true);
        let closed = with!((on_popout_toggle) move |()| {
            let handed_over = keep_open_on_next_menu_close.replace(false);
            if !(handed_over && picker_is_open.get()) {
                on_popout_toggle.call(false);
            }
        });
        let menu = with!((message, channel, handle_delete, on_popout_toggle) move |close: Callback| {
            let close = with!((on_popout_toggle) move |()| {
                if !keep_open_on_next_menu_close.get() || !picker_is_open.get() {
                    on_popout_toggle.call(false);
                }
                close.run();
            });
            jsx! {
                <MessageContextMenu message={&message} sourceChannel={Some(channel.clone())} onClose={close} onDelete={handle_delete.clone()}
                    onOpenReactionPicker={move || keep_open_on_next_menu_close.set(true)} />
            }
        });
        let config = ContextMenuConfig { on_close: Some(Callback::new(closed)), ..Default::default() };
        context_menu_commands::open_from_element_left_start(&event, menu, None, config);
    });
    let button = |label: Str, icon: Node, danger: bool, press: Callback<MouseEvent>| jsx! {
        <MessageActionBarButton label={label} icon={icon} danger={danger} onPress={press} />
    };
    let more = |hidden: bool| jsx! {
        <MessageActionBarButton key="more" ref={more_button} icon={jsx! { <MoreIcon size={20} /> }} label={tr!("More")} hidden={hidden}
            onPressStart={more_pressed.clone()} onPress={open_menu.clone()} isActive={more_menu_open} />
    };
    let reply = || {
        let press = with!((message, channel) move |event: MouseEvent| reply_from_event(&message, Some(&channel), &event));
        button(tr!("Reply"), jsx! { <ReplyIcon size={20} /> }, false, Callback::new(press))
    };
    let expanded = || {
        let debug = with!((message) move |_| slots::MESSAGE_DEBUG.call(message.clone()));
        let unread = with!((message) move |_| request_mark_message_unread(&message));
        let pin = with!((message) move |event: MouseEvent| request_message_pin(&message, event.shift_key()));
        let pin_label = if message.pinned { tr!("Unpin message") } else { tr!("Pin message") };
        jsx! { <>
            {state::user_settings().developer_mode().then(|| button(tr!("Debug message"), jsx! { <DebugMessageIcon size={20} /> }, false, Callback::new(debug)))}
            {(!may.is_previewing).then(|| button(tr!("Mark as unread"), jsx! { <MarkAsUnreadIcon size={20} /> }, false, Callback::new(unread)))}
            {(message.is_user_message() && may.can_pin_message)
                .then(|| button(pin_label, jsx! { <PinIcon size={20} /> }, false, Callback::new(pin)))}
            {(shows_edit && can_reply).then(reply)}
        </> }
    };
    let sent = || {
        let edit = with!((message) move |_| start_message_edit(&message));
        let forward = with!((message, channel) move |_| request_message_forward(message.clone(), Some(channel.clone())));
        let thread = with!((message, channel) move |_| slots::OPEN_CREATE_THREAD.call((channel.clone(), Some(message.clone()))));
        let delete = with!((handle_delete) move |event: MouseEvent| handle_delete.call(event.shift_key()));
        let hides_more = shows_all && may.can_delete_message;
        let quick = emojis.iter().filter(|_| may.can_add_reactions && shows_quick).map(|emoji| jsx! {
            <QuickReactionButton key={emoji.id.map_or_else(|| emoji.unique_name.clone(), |id| id.to_string().into())}
                emoji={emoji} hidden={shows_all} onReact={&react} />
        });
        jsx! { <>
            {quick.collect::<Vec<_>>()}
            {shows_all.then(expanded)}
            {may.can_add_reactions.then(|| jsx! {
                <Popout render={picker.clone()} position={Placement::LEFT_START} uniqueId={format!("emoji_picker-actionbar-{}", message.id)}
                    returnFocusRef={return_focus.clone()} shouldAutoUpdate={false} animationType={PopoutAnimation::None}
                    onOpen={with!((toggle_picker) move || toggle_picker.call(true))}
                    onClose={with!((toggle_picker) move || toggle_picker.call(false))}>
                    <MessageActionBarButton ref={picker_button} icon={jsx! { <AddReactionIcon size={20} /> }} label={tr!("Add reaction")}
                        isActive={picker_open.get()} dataAction="message-add-reaction-button" />
                </Popout>
            })}
            {shows_edit.then(|| button(tr!("Edit message"), jsx! { <EditMessageIcon size={20} /> }, false, Callback::new(edit)))}
            {(can_reply && !shows_edit).then(reply)}
            {(can_forward && may.can_forward_message).then(|| button(tr!("Forward"), jsx! { <ForwardIcon size={20} /> }, false, Callback::new(forward)))}
            {may.can_create_thread.then(|| button(tr!("Create thread"), create_thread_icon(20), false, Callback::new(thread)))}
            {hides_more.then(|| button(tr!("Delete message"), jsx! { <DeleteIcon size={20} /> }, true, Callback::new(delete)))}
            {more(hides_more)}
        </> }
    };
    let failed = || {
        let retry = with!((message) move |_| retry_message(&message));
        let delete = with!((message) move |_| delete_failed_message(&message));
        jsx! { <>
            {button(tr!("Try again"), jsx! { <RetryIcon size={20} /> }, false, Callback::new(retry))}
            {button(tr!("Delete message"), jsx! { <DeleteIcon size={20} /> }, true, Callback::new(delete))}
        </> }
    };
    let content = match &*message.state {
        message_states::SENT if only_more => more(false),
        message_states::SENT => sent(),
        message_states::FAILED => failed(),
        _ => Node::Empty,
    };
    jsx! {
        <div ref={bar} className={styles::actionBarContainer} data-flx="channel.message-action-bar.message-action-bar-core.action-bar-container">
            <div className={styles::actionBar} role="group" aria-label={tr!("Message actions")} data-message-actions="true"
                data-flx="channel.message-action-bar.message-action-bar-core.action-bar">
                {content}
            </div>
        </div>
    }
}

pub fn message_action_bar(given: slots::MessageActionBar) -> Node {
    let slots::MessageActionBar { message, channel, is_active, handle_delete, on_popout_toggle } = given;
    jsx! {
        <MessageActionBar message={message} sourceChannel={channel} isActive={is_active} handleDelete={handle_delete} onPopoutToggle={on_popout_toggle} />
    }
}

#[component]
fn MessageActionBar(
    message: Rc<Message>,
    source_channel: Rc<Channel>,
    is_active: bool,
    handle_delete: Callback<bool>,
    on_popout_toggle: Callback<bool>,
) -> Node {
    let Some(permissions) = get_message_permissions(&message, Some(source_channel.clone())) else { return Node::Empty };
    jsx! {
        <MessageActionBarCore message={message} permissions={permissions} isActive={is_active} handleDelete={handle_delete}
            onPopoutToggle={on_popout_toggle} />
    }
}
