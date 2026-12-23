// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/BlockedMessageGroups.tsx

use super::channel_divider::ChannelDivider;
use super::channel_message::MessageBehaviorOverrides;
use super::message_group::{MessageGroup, MessageGroupRenderWrapper};
use super::message_grouping_utils::{ChannelStreamItem, ChannelStreamType};
use super::message_node_selectors::get_message_selector;
use super::message_view_context::MessagePreviewContext;
use base::{tr, Id};
use css::{BlockedMessageGroups as styles, ChannelMessages as stream_styles};
use state::{Channel, Message};
use std::rc::Rc;
use ui_base::state::keyboard_mode;
use view::prelude::*;

const MESSAGE_SCROLLER_SELECTOR: &str = "[data-fluxer-scroll-container=\"true\"]";
const SCROLLER_BOTTOM_EPSILON: f64 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CollapsedVariant {
    Blocked,
    Spammer,
}

fn focus_without_scrolling(element: &HtmlElement) {
    let options = web::FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

/// The messages of blocked people or of spammers, folded into one line that opens.
#[component]
pub fn BlockedMessageGroups(
    channel: Rc<Channel>,
    message_groups: Vec<ChannelStreamItem>,
    /// The first message of the group that opens; `None` closes it.
    on_reveal: Callback<Option<Id>>,
    revealed: bool,
    has_unread: bool,
    compact: bool,
    message_group_spacing: f64,
    variant: CollapsedVariant,
    class_name: Option<Str>,
    message_preview_context: Option<MessagePreviewContext>,
    message_behavior_overrides: Option<MessageBehaviorOverrides>,
    message_row_class_name: Option<Str>,
    message_actions_class_name: Option<Str>,
    render_message_actions: Option<Callback<Rc<Message>, Node>>,
    render_message_wrapper: Option<Callback<MessageGroupRenderWrapper, Node>>,
    suppress_unread_indicator: bool,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let toggle = use_ref(|| None::<HtmlElement>);
    let content = use_ref(|| None::<HtmlElement>);
    let scroll_frame = use_ref(|| None::<Frame>);
    let was_revealed = use_ref(|| revealed);
    let revealed_by_keyboard = use_ref(|| false);
    let focus_within_content = use_ref(|| false);
    let content_id = use_id();
    let mut messages = message_groups.iter().filter_map(ChannelStreamItem::message);
    let first_message_id = messages.next().map(|message| message.id);
    let count = usize::from(first_message_id.is_some()) + messages.count();

    let handle_click = with!((on_reveal) move |event: MouseEvent| {
        revealed_by_keyboard.set(event.detail() == 0);
        let scroller = container.get().and_then(|at| at.closest(MESSAGE_SCROLLER_SELECTOR).ok()?);
        let was_at_bottom = scroller.as_ref().is_some_and(|scroller| {
            f64::from(scroller.scroll_height()) - dom::scroll_top(scroller) - f64::from(scroller.client_height())
                < SCROLLER_BOTTOM_EPSILON
        });
        if revealed {
            on_reveal.call(None);
        } else if first_message_id.is_some() {
            on_reveal.call(first_message_id);
        } else {
            return;
        }
        if let Some(scroller) = scroller.filter(|_| was_at_bottom) {
            scroll_frame.set(Some(Frame::next(move |_| scroller.set_scroll_top(scroller.scroll_height()))));
        }
    });

    use_effect((), move || {
        let container = container.get()?;
        let is_inside = move |target: Option<web::EventTarget>| {
            let node = target.and_then(|target| target.dyn_into::<web::Node>().ok());
            node.is_some_and(|node| content.get().is_some_and(|content| content.contains(Some(&node))))
        };
        Some((
            Listener::new(&container, "focusin", move |event: web::FocusEvent| {
                focus_within_content.set(is_inside(event.target()));
            }),
            Listener::new(&container, "focusout", move |event: web::FocusEvent| {
                if !is_inside(event.related_target()) {
                    focus_within_content.set(false);
                }
            }),
        ))
    });
    let channel_id = channel.id;
    use_layout_effect((channel_id, revealed), move || {
        if was_revealed.replace(revealed) == revealed {
            return;
        }
        let by_keyboard = revealed_by_keyboard.replace(false);
        if !keyboard_mode().enabled() {
            focus_within_content.set(false);
            return;
        }
        if revealed {
            let selector = get_message_selector(Some(channel_id), None);
            let first = content.get().filter(|_| by_keyboard).and_then(|content| content.query_selector(&selector).ok()?);
            if let Some(first) = first.and_then(|first| first.dyn_into::<HtmlElement>().ok()) {
                if first.tab_index() < 0 {
                    first.set_tab_index(-1);
                }
                focus_without_scrolling(&first);
            }
        } else if focus_within_content.replace(false) {
            if let Some(toggle) = toggle.get() {
                focus_without_scrolling(&toggle);
            }
        }
    });
    use_effect((), move || move || drop(scroll_frame.take()));

    let message_nodes = || {
        let mut nodes: Vec<Node> = Vec::new();
        let mut group: Vec<Rc<Message>> = Vec::new();
        let mut group_id: Option<Id> = None;
        let mut drawn = 0;
        let mut flush = |nodes: &mut Vec<Node>, group: &mut Vec<Rc<Message>>| {
            let Some(first) = group.first().map(|message| message.id) else { return };
            if drawn > 0 && message_group_spacing > 0.0 {
                nodes.push(jsx! {
                    <div key={format!("blocked-group-spacer-{first}")} className={stream_styles::groupSpacer} aria-hidden="true"
                        data-flx="channel.blocked-message-groups.group-spacer" />
                });
            }
            drawn += 1;
            let prefix = if variant == CollapsedVariant::Spammer { "spammer-messages" } else { "blocked-messages" };
            nodes.push(jsx! {
                <MessageGroup key={first.to_string()} messages={std::mem::take(group)} channel={&channel}
                    messageDisplayCompact={compact} idPrefix={prefix} previewContext={message_preview_context}
                    behaviorOverrides={message_behavior_overrides.clone()} messageRowClassName={message_row_class_name.clone()}
                    messageActionsClassName={message_actions_class_name.clone()}
                    renderMessageActions={render_message_actions.clone()} renderMessageWrapper={render_message_wrapper.clone()} />
            });
        };
        for (index, item) in message_groups.iter().enumerate() {
            if let Some(message) = item.message() {
                if group_id != item.group_id {
                    flush(&mut nodes, &mut group);
                    group_id = item.group_id;
                }
                group.push(message.clone());
            } else if item.kind == ChannelStreamType::Divider {
                if item.unread_id.is_some() && (suppress_unread_indicator || index == 0) {
                    continue;
                }
                if !group.is_empty() {
                    flush(&mut nodes, &mut group);
                    group_id = None;
                }
                let key = match (item.unread_id, &item.content_key) {
                    (Some(unread), _) => format!("unread-divider-{unread}"),
                    (None, Some(key)) if !key.is_empty() => key.to_string(),
                    _ => format!("divider-{index}"),
                };
                nodes.push(jsx! {
                    <ChannelDivider key={key} spacing={message_group_spacing} red={item.unread_id.is_some()}
                        id={item.unread_id.map(|_| "new-messages-bar")} data-flx="channel.blocked-message-groups.message-nodes.divider">
                        {item.text()}
                    </ChannelDivider>
                });
            }
        }
        flush(&mut nodes, &mut group);
        nodes
    };
    let leading_unread_divider =
        message_groups.first().is_some_and(|item| item.kind == ChannelStreamType::Divider && item.unread_id.is_some());
    jsx! {
        <div ref={container} className={cx![styles::container, class_name]} data-flx="channel.blocked-message-groups.container">
            {(has_unread && (!revealed || leading_unread_divider)).then(|| jsx! {
                <ChannelDivider spacing={message_group_spacing} red={true} id="new-messages-bar"
                    data-flx="channel.blocked-message-groups.collapsed-unread-divider" />
            })}
            <button ref={toggle} type="button" className={styles::toggle} onClick={handle_click} aria-expanded={revealed}
                aria-controls={content_id.clone()} data-flx="channel.blocked-message-groups.toggle.click.button">
                {match variant {
                    CollapsedVariant::Spammer => tr!("{count, plural, one {# potential spammer message} other {# potential spammer messages}}", count = count),
                    CollapsedVariant::Blocked => tr!("{count, plural, one {# blocked message} other {# blocked messages}}", count = count),
                }}
            </button>
            {revealed.then(|| jsx! {
                <div ref={content} id={content_id} className={styles::content} data-blocked-messages="true"
                    data-flx="channel.blocked-message-groups.content">
                    {message_nodes()}
                </div>
            })}
        </div>
    }
}
