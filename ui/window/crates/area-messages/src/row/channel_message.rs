// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessage.tsx

use super::embed_render_utils::should_hide_content;
use super::message_accessible_name::build_message_accessible_name;
use super::message_component_utils::{get_message_component, is_thread_starter};
use super::message_hover_state::{use_message_hover_state, MessageHoverState};
use super::message_view_context::{
    MessagePreviewContext, MessagePreviewOverrides, MessageViewContextValue, MESSAGE_VIEW_CONTEXT,
};
use base::constants::channel_constants::{message_states, message_types};
use base::{tr, Id};
use css::Message as styles;
use markdown::text::parse_cache::parse_markdown_content;
use markdown::MarkdownContext;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use state::messaging::message_commands;
use state::read_state::read_state_commands::mark_as_unread;
use state::slots::{self, AskedOfMessage, MessageActionBar, MessageCommand, MessageMenu};
use state::user::nickname_utils::{format_name_for_streamer_mode, get_nickname};
use state::{message_edit, message_focus, message_reply, user_settings, users, Channel, Message};
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui::FocusRing;
use ui_base::accessibility::accessibility;
use ui_base::state::keyboard_mode;
use view::prelude::*;

const DOUBLE_CLICK_INTERACTIVE_TARGET_SELECTOR: &str =
    "a, button, input, textarea, select, video, audio, [role=\"button\"], [contenteditable=\"true\"]";

fn is_display_system_message(message: &Message) -> bool {
    !matches!(message.kind, message_types::DEFAULT | message_types::REPLY)
}

fn is_stage_system_message(message: &Message) -> bool {
    matches!(
        message.kind,
        message_types::STAGE_START
            | message_types::STAGE_END
            | message_types::STAGE_SPEAKER
            | message_types::STAGE_RAISE_HAND
            | message_types::STAGE_TOPIC
    )
}

fn spawn_mark_as_unread(channel_id: Id, message_id: Id) {
    view::spawn(async move {
        let _ = mark_as_unread(channel_id, message_id).await;
    });
}

/// The link under the mouse, or the picture of the emoji or sticker.
fn get_context_menu_link_url(target: Option<web::Element>) -> Option<Str> {
    let target = target.filter(|target| target.is_instance_of::<HtmlElement>())?;
    let anchor = target.closest("a").ok().flatten().and_then(|anchor| anchor.dyn_into::<web::HtmlAnchorElement>().ok());
    if let Some(href) = anchor.map(|anchor| anchor.href()).filter(|href| !href.is_empty()) {
        return Some(href.into());
    }
    let media = target.closest("[data-message-emoji=\"true\"], [data-message-sticker=\"true\"]").ok()??;
    let image = if media.is_instance_of::<web::HtmlImageElement>() { media } else { media.query_selector("img").ok()?? };
    let image = image.dyn_into::<web::HtmlImageElement>().ok()?;
    let url = Some(image.current_src()).filter(|url| !url.is_empty()).unwrap_or_else(|| image.src());
    (!url.is_empty()).then(|| url.into())
}

/// What a preview decides instead of the stores.
#[derive(Clone, PartialEq, Default)]
pub struct MessageBehaviorOverrides {
    pub message_group_spacing: Option<f64>,
    pub message_display_compact: Option<bool>,
    pub is_editing: Option<bool>,
    pub is_replying: Option<bool>,
    pub is_highlight: Option<bool>,
    pub force_unknown_message_type: Option<bool>,
    pub context_menu_open: bool,
    pub disable_context_menu: bool,
    pub disable_context_menu_tracking: bool,
    pub disable_double_click: bool,
}

/// `Message`: one message with everything in it.
#[component]
pub fn ChannelMessage(
    channel: Rc<Channel>,
    message: Rc<Message>,
    prev_message: Option<Rc<Message>>,
    on_edit: Option<Callback<HtmlElement>>,
    preview_context: Option<MessagePreviewContext>,
    should_group: bool,
    preview_overrides: Option<MessagePreviewOverrides>,
    remove_top_spacing: bool,
    is_jump_target: bool,
    behavior_overrides: Option<MessageBehaviorOverrides>,
    compact: Option<bool>,
    id_prefix: Option<Str>,
    suppress_message_actions: bool,
    on_heading_activate: Option<Callback>,
) -> Node {
    let is_focused_within = use_state(|| false);
    let element = use_ref(|| None::<HtmlElement>);
    let focus_ring_anchor = use_ref(|| None::<HtmlElement>);
    let overrides = behavior_overrides.unwrap_or_default();
    let tracked_context_menu_open = use_context_menu_hover_state(element, !overrides.disable_context_menu_tracking);
    let context_menu_open =
        if overrides.disable_context_menu_tracking { overrides.context_menu_open } else { tracked_context_menu_open };
    let compact = compact
        .or(overrides.message_display_compact)
        .unwrap_or_else(|| user_settings().get_message_display_compact());
    let (channel_id, message_id) = (channel.id, message.id);
    let is_editing =
        overrides.is_editing.unwrap_or_else(|| message_edit().is_editing(message.channel_id, message_id));
    let is_replying =
        overrides.is_replying.unwrap_or_else(|| message_reply().is_replying(message.channel_id, message_id));
    let is_highlight = overrides.is_highlight.unwrap_or_else(|| message_reply().is_highlight(message_id));
    let force_unknown = overrides.force_unknown_message_type.unwrap_or(false);
    let message_group_spacing =
        overrides.message_group_spacing.unwrap_or_else(|| accessibility().message_group_spacing_value(compact));
    let author_name = preview_overrides
        .as_ref()
        .and_then(|overrides| overrides.display_name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| get_nickname(&message.author, channel.guild_id, Some(channel_id)));
    let nodes = parse_markdown_content(&message.content, MarkdownContext::StandardWithJumbo);
    let aria_label = build_message_accessible_name(&message, &channel, &author_name, &nodes);
    let is_preview = preview_context.is_some();
    let is_in_settings = preview_context == Some(MessagePreviewContext::Settings);

    let handle_delete = use_latest(with!((message) move |bypass_confirm: bool| {
        if bypass_confirm {
            message_commands::remove(message.channel_id, message.id);
        } else {
            message_commands::show_delete_confirmation(&message, None, true);
        }
    }));
    let handle_alt_click = with!((message) move |event: MouseEvent| {
        if event.alt_key() {
            spawn_mark_as_unread(message.channel_id, message.id);
        }
    });
    let handle_alt_key_down = with!((message) move |event: KeyboardEvent| {
        if event.alt_key() && matches!(event.key().as_str(), "Enter" | " " | "Spacebar" | "Space") {
            event.prevent_default();
            spawn_mark_as_unread(message.channel_id, message.id);
        }
    });
    let disable_double_click = overrides.disable_double_click;
    let handle_double_click = with!((message, channel) move |event: MouseEvent| {
        let is_interactive = |target: web::Element| target.closest(DOUBLE_CLICK_INTERACTIVE_TARGET_SELECTOR).ok().flatten().is_some();
        if disable_double_click
            || !accessibility().message_double_click_actions()
            || is_in_settings
            || message.state != message_states::SENT
            || !message.is_user_message()
            || is_editing
            || event.target_element().is_some_and(is_interactive)
        {
            return;
        }
        let Some(may) = slots::MESSAGE_PERMISSIONS.call((message.clone(), channel.clone())) else { return };
        if !may.can_send_messages {
            return;
        }
        if may.can_edit_message && message.message_snapshots.is_none() {
            message_commands::start_edit(message.channel_id, message.id, &message.content);
        } else if !is_replying {
            let (message, channel) = (message.clone(), Some(channel.clone()));
            slots::MESSAGE_COMMAND.call(AskedOfMessage { command: MessageCommand::Reply, message, channel });
        }
    });
    let disable_context_menu = overrides.disable_context_menu;
    let handle_context_menu = with!((message, channel, handle_delete) move |event: MouseEvent| {
        if disable_context_menu {
            event.prevent_default();
            return;
        }
        if is_in_settings || message.state == message_states::SENDING || is_editing {
            return;
        }
        event.prevent_default();
        message_focus().hold_context_focus(channel.id, message.id, Some(message.clone()), Some(channel.clone()));
        let link_url = get_context_menu_link_url(event.target_element());
        let menu = with!((message, channel, handle_delete) move |on_close: Callback| {
            slots::MESSAGE_MENU.call(MessageMenu {
                message: message.clone(),
                source_channel: Some(channel.clone()),
                link_url: link_url.clone(),
                on_delete: Some(handle_delete.clone()),
                on_close,
                inline_media_items: None,
                media_links: None,
                inline_sticker_items: None,
                media_links: None,
                media_submenu: None,
                hide_reply: false,
            })
        });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });

    let keyboard_mode_enabled = keyboard_mode().enabled();
    let MessageHoverState { is_hovering, is_popout_open, handle_popout_toggle } =
        use_message_hover_state(element, context_menu_open);
    let handle_focus = with!((message, channel) move |_: FocusEvent| {
        if keyboard_mode_enabled {
            is_focused_within.set(true);
            message_focus().focus_message(channel.id, message.id, Some(message.clone()), Some(channel.clone()));
        }
    });
    let handle_blur = move |event: FocusEvent| {
        let next = event.related_target().and_then(|target| target.dyn_into::<web::Node>().ok());
        if next.is_some_and(|next| element.get().is_some_and(|element| element.contains(Some(&next)))) {
            return;
        }
        is_focused_within.set(false);
        message_focus().blur_message(channel_id, message_id);
    };
    let focused = is_focused_within.get();
    use_effect(
        (channel.clone(), context_menu_open, focused, keyboard_mode_enabled, message.clone()),
        with!((message, channel) move || {
            if !keyboard_mode_enabled {
                return;
            }
            if context_menu_open {
                message_focus().hold_context_focus(channel_id, message_id, Some(message), Some(channel));
                return;
            }
            message_focus().release_context_focus(channel_id, message_id);
            if !focused {
                message_focus().clear_focused_message_if_matches(channel_id, message_id);
            }
        }),
    );
    let focused_now = use_ref(|| false);
    focused_now.set(focused);
    use_effect((channel_id, message_id), move || {
        move || {
            if focused_now.get() {
                message_focus().clear_focused_message_if_matches(channel_id, message_id);
            }
        }
    });
    let was_editing = use_ref(|| false);
    use_effect((is_editing, on_edit.clone()), move || {
        if !was_editing.replace(is_editing) && is_editing {
            if let (Some(on_edit), Some(element)) = (on_edit, element.get()) {
                on_edit.call(element);
            }
        }
    });
    use_effect(keyboard_mode_enabled, move || {
        if !keyboard_mode_enabled {
            is_focused_within.set(false);
            return;
        }
        let Some(element) = element.get() else { return };
        let active = element.owner_document().and_then(|document| document.active_element());
        if active.is_some_and(|active| element.contains(Some(&active))) {
            is_focused_within.set(true);
        }
    });

    let hides_content = should_hide_content(&message, &nodes);
    let is_keyboard_focused = keyboard_mode_enabled && focused;
    let is_grouped = should_group && !is_display_system_message(&message);
    let applies_spacing =
        !should_group && !remove_top_spacing && preview_context != Some(MessagePreviewContext::ListPopout);
    let system_follows_system = should_group
        && is_display_system_message(&message)
        && prev_message.is_some_and(|previous| is_display_system_message(&previous));
    let is_mentioned = message.is_mentioned();
    let class_name = cx![
        if compact { styles::messageCompact } else { styles::message },
        (is_hovering && !is_preview).then_some(styles::messageHovered),
        is_editing.then_some(styles::messageEditing),
        (!compact && is_grouped).then_some(styles::messageGrouped),
        system_follows_system.then_some(styles::systemMessageFollowsSystem),
        (!is_preview && is_mentioned && !is_stage_system_message(&message)).then_some(styles::messageMentioned),
        (!is_preview && (is_replying || is_highlight || is_jump_target))
            .then_some(if is_replying { styles::messageReplying } else { styles::messageHighlight }),
        (message.kind == message_types::CLIENT_SYSTEM && message.author.id == Id(0)).then_some(styles::messageClientSystem),
        (!is_preview && (context_menu_open || is_popout_open)).then_some(styles::contextMenuActive),
        is_preview.then_some(styles::messagePreview),
        (!compact && (message.content.is_empty() || hides_content) && !is_editing && message.is_user_message())
            .then_some(styles::messageNoText),
        (is_keyboard_focused && !is_preview).then_some(styles::keyboardFocused),
        (is_keyboard_focused && !is_preview).then_some("keyboard-focus-active"),
        (applies_spacing && is_preview).then_some(styles::messagePreviewSpacing),
    ];
    let shows_action_bar =
        !is_preview && !suppress_message_actions && message.state != message_states::SENDING && !is_editing;
    let is_action_bar_forced = is_keyboard_focused || context_menu_open || is_popout_open;
    let is_action_bar_active = is_hovering || is_action_bar_forced;
    let was_action_bar_active = use_ref(|| false);
    if is_action_bar_active {
        was_action_bar_active.set(true);
    }
    let yes = |is: bool| is.then_some("true");
    let kind_name = message_types::ENTRIES.iter().find(|(_, kind)| *kind == message.kind).map(|(name, _)| Str::Static(name));
    let is_reply = message.kind == message_types::REPLY || (message.message_reference.is_some() && !message.is_crosspost_copy());
    let spacing = (applies_spacing && is_preview).then(|| px(message_group_spacing));
    let action_bar = (shows_action_bar && was_action_bar_active.get()).then(|| {
        slots::MESSAGE_ACTION_BAR.call(MessageActionBar {
            message: message.clone(),
            channel: channel.clone(),
            is_active: is_action_bar_active,
            handle_delete: handle_delete.clone(),
            on_popout_toggle: handle_popout_toggle.clone(),
        })
    });
    let content = MESSAGE_VIEW_CONTEXT.provide(
        Some(MessageViewContextValue {
            channel: channel.clone(),
            message: message.clone(),
            should_group,
            is_hovering,
            message_display_compact: compact,
            preview_context,
            preview_overrides,
            handle_delete,
            on_popout_toggle: Some(handle_popout_toggle),
            suppress_message_actions,
            on_heading_activate,
        }),
        get_message_component(&message, &channel, force_unknown),
    );
    let (channel_attr, message_attr) = (channel_id.to_string(), message_id.to_string());
    jsx! {
        <>
            <FocusRing enabled={keyboard_mode_enabled} offset={-2} ringTarget={focus_ring_anchor}>
                <div
                    role="article"
                    aria-label={aria_label}
                    aria-roledescription={tr!("Message")}
                    id={format!("{}-{channel_id}-{message_id}", id_prefix.as_deref().unwrap_or("message"))}
                    data-message-id={&message_attr}
                    data-channel-id={&channel_attr}
                    data-flx-message-id={&message_attr}
                    data-flx-message-type={kind_name.unwrap_or_else(|| message.kind.to_string().into())}
                    data-flx-channel-id={&channel_attr}
                    data-flx-guild-id={channel.guild_id.map(|id| id.to_string())}
                    data-flx-author-id={message.author.id.to_string()}
                    data-flx-author-username={format_name_for_streamer_mode(&message.author.username)}
                    data-flx-author-name={author_name}
                    data-flx-author-self={yes(Some(message.author.id) == users().current_user_id())}
                    data-flx-author-bot={yes(message.author.bot)}
                    data-flx-author-webhook={yes(message.webhook_id.is_some())}
                    data-flx-reply={yes(is_reply)}
                    data-flx-blocked={yes(message.is_blocked())}
                    data-flx-pinned={yes(message.pinned)}
                    data-flx-call={yes(message.kind == message_types::CALL)}
                    data-flx-system={yes(message.is_system_message())}
                    data-flx-mentioned={yes(is_mentioned)}
                    data-flx-edited={yes(message.edited_timestamp.is_some())}
                    data-flx-compact={yes(compact)}
                    data-flx-grouped={yes(is_grouped)}
                    data-flx-action-bar={yes(shows_action_bar)}
                    data-flx-action-bar-active={yes(shows_action_bar && is_action_bar_active)}
                    data-flx-action-bar-forced={yes(shows_action_bar && is_action_bar_forced)}
                    tabIndex={-1}
                    className={class_name}
                    ref={element}
                    onClick={handle_alt_click}
                    onDoubleClick={handle_double_click}
                    onKeyDown={handle_alt_key_down}
                    onFocus={handle_focus}
                    onBlur={handle_blur}
                    onContextMenu={handle_context_menu}
                    style={style! { "touch-action" => "pan-x pan-y", "user-select" => "text", "margin-top" => spacing }}
                    data-flx="channel.message.article.alt-click"
                >
                    <div ref={focus_ring_anchor} aria-hidden="true" className={styles::focusRingAnchor}
                        data-flx="channel.message.focus-ring-anchor" />
                    {content}
                    {action_bar}
                </div>
            </FocusRing>
            {is_thread_starter(&message, &channel, force_unknown).then(|| slots::THREAD_STARTER_DIVIDER.call(message.clone()))}
        </>
    }
}
