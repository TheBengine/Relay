// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/popouts/ReactionTooltip.tsx

use super::message_reactions_modal::MessageReactionsModal;
use super::reaction_utils::{get_reaction_tooltip, use_emoji_url};
use base::wire::Reaction;
use base::{tr, Id, Str};
use state::messaging::counted_set_manager::FetchStatus;
use state::messaging::counted_set_users_fetch::CountedSetUsersFetchOptions;
use state::messaging::reaction_commands::get_reactions;
use state::{message_reactions, Message};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::emoji_tooltip::EmojiTooltipContent;
use ui_base::floating::Placement;
use ui_base::state::keyboard_mode;
use ui_base::tooltip::{use_hover_floating_tooltip, HoverFloatingTooltipSurface, HoverFloatingTooltipTrigger};
use view::prelude::*;

/// Costs nothing until the pointer or the focus gets there.
#[component]
pub fn ReactionTooltip(
    message: Rc<Message>,
    reaction: Reaction,
    hovered_emoji_url: Option<Str>,
    on_tooltip_hover_change: Callback<bool>,
    children: Node,
) -> Node {
    // Once armed: what got the focus, if it was the focus.
    let armed = use_state(|| None::<Option<HtmlElement>>);
    if let Some(focus_target) = armed.get() {
        return jsx! {
            <ArmedReactionTooltip message={message} reaction={reaction} hoveredEmojiUrl={hovered_emoji_url}
                onTooltipHoverChange={on_tooltip_hover_change} focusTarget={focus_target}>{children}</ArmedReactionTooltip>
        };
    }
    let attrs = Attrs::new()
        .on("pointerenter", move |_: PointerEvent| armed.set(Some(None)))
        .on("focus", move |event: FocusEvent| armed.set(Some(event.current_target().dyn_into().ok())));
    children.only().with_attrs(attrs)
}

#[component]
fn ArmedReactionTooltip(
    message: Rc<Message>,
    reaction: Reaction,
    hovered_emoji_url: Option<Str>,
    on_tooltip_hover_change: Callback<bool>,
    focus_target: Option<HtmlElement>,
    children: Node,
) -> Node {
    let tooltip = use_hover_floating_tooltip(500, Placement::TOP);
    let show = tooltip.show.clone();
    use_layout_effect((), move || {
        let has_focus = focus_target.is_some_and(|target| target.matches(":focus-within").unwrap_or(false));
        if has_focus && rx::untracked(|| keyboard_mode().enabled()) {
            show.call(());
        }
    });
    let is_open = tooltip.is_open;
    use_effect(is_open, move || on_tooltip_hover_change.call(is_open));
    let (channel_id, message_id, count) = (message.channel_id, message.id, reaction.count);
    let status = message_reactions().get_fetch_status(message_id, &reaction.emoji);
    let has_retried = use_ref(|| false);
    let emoji = reaction.emoji.clone();
    use_effect((is_open, count, status), with!((emoji) move || {
        if !is_open || status == FetchStatus::Success {
            has_retried.set(false);
        }
        if !is_open || matches!(status, FetchStatus::Pending | FetchStatus::Success) {
            return;
        }
        if status == FetchStatus::Error && has_retried.replace(true) {
            return;
        }
        fetch_few(channel_id, message_id, emoji, count);
    }));
    let fallback = use_emoji_url(&emoji, false);
    let hide = tooltip.hide.clone();
    let open_all = with!((reaction) move || {
        hide.call(());
        let reaction = reaction.clone();
        modal_commands::push(move || jsx! {
            <MessageReactionsModal channelId={channel_id} messageId={message_id} openToReaction={reaction.clone()} />
        });
    });
    let key = emoji.id.value().map_or_else(|| emoji.name.clone(), |id| id.to_string().into());
    jsx! {
        <>
            <HoverFloatingTooltipTrigger tooltip={tooltip.clone()}>{children}</HoverFloatingTooltipTrigger>
            <HoverFloatingTooltipSurface tooltip={tooltip} data-flx="messaging.reaction-tooltip.div">
                <EmojiTooltipContent emojiUrl={hovered_emoji_url.or(fallback)} emojiAlt={emoji.name.clone()} emojiKey={key}
                    primaryContent={get_reaction_tooltip(&message, &emoji)} subtext={tr!("Click to view all reactions")}
                    isLoading={status == FetchStatus::Pending} interactive={true} onClick={open_all}
                    data-flx="messaging.reaction-tooltip.emoji-tooltip-content.click" />
            </HoverFloatingTooltipSurface>
        </>
    }
}

/// The three names the tooltip shows.
fn fetch_few(channel_id: Id, message_id: Id, emoji: base::wire::ReactionEmoji, count: u32) {
    view::spawn(async move {
        let options = CountedSetUsersFetchOptions { limit: Some(3), after: None, total_count: Some(count) };
        // The store remembers that it failed.
        let _ = get_reactions(channel_id, message_id, &emoji, options).await;
    });
}
