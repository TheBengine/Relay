// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageReactions.tsx

use super::reaction_tooltip::ReactionTooltip;
use super::reaction_utils::{get_emoji_name, get_reaction_key, to_reaction_emoji, use_emoji_url};
use base::constants::guild_constants::guild_operations;
use base::constants::channel_constants::message_types;
use base::wire::Reaction;
use base::{numbers, texts, tr, Permissions};
use css::MessageReactions as styles;
use icons::{SmileyIcon, Weight};
use shared::use_hover::use_hover;
use state::channel::channel_utils::is_system_dm_channel;
use state::emoji::emoji_types::FlatEmoji;
use state::messaging::reaction_commands::{add_reaction, remove_reaction};
use state::messaging::reaction_utils::emoji_equals;
use state::slots::{self, EmojiMenu, EmojiPick};
use state::{channels, guild_members, guild_verification, guilds, message_reactions, permission, relationships, users, Message};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::motion::{self, AnimatePresence, Transition};
use ui_base::target;
use ui_base::popover::{Popout, PopoutAnimation, PopoutRender};
use ui_base::scroll_manager::message_node_selectors::enclosing_message_return_focus;
use ui_base::state::keyboard_mode;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// `canAddReactions` of `getMessagePermissions`
pub fn can_add_reactions(message: &Message) -> bool {
    let Some(channel) = channels().get_channel(message.channel_id) else { return false };
    if message.is_client_system_message()
        || message.kind == message_types::THREAD_STARTER_MESSAGE
        || is_system_dm_channel(&channel)
        || relationships().is_blocked(message.author.id)
    {
        return false;
    }
    if channel.is_private() {
        return true;
    }
    let is_disabled = channel
        .guild_id
        .and_then(|guild| guilds().get_guild(guild))
        .is_some_and(|guild| guild.disabled_operations & guild_operations::REACTIONS != 0);
    !is_disabled
        && permission().can(Permissions::ADD_REACTIONS, &*channel)
        && channel.guild_id.is_some_and(|guild| guild_verification().can_access_guild(guild))
        && !guild_members().is_user_timed_out(channel.guild_id, users().current_user_id())
}

/// Puts the reaction there, or takes it away if it is there already.
pub fn toggle_reaction(message: &Message, emoji: &FlatEmoji) {
    if message.is_client_system_message() {
        return;
    }
    let emoji = to_reaction_emoji(emoji);
    let reactions = rx::untracked(|| message_reactions().get_message_reactions(message.id));
    let is_mine = reactions.iter().any(|reaction| emoji_equals(&reaction.emoji, &emoji) && reaction.me.value() == Some(&true));
    if is_mine {
        remove_reaction(message.channel_id, message.id, &emoji, None);
    } else {
        add_reaction(message.channel_id, message.id, &emoji);
    }
}

#[component]
fn MessageReactionItem(message: Rc<Message>, reaction: Reaction, is_preview: bool, disable_interaction: bool) -> Node {
    let (hover_ref, is_hovering) = use_hover();
    let count = reaction.count;
    let prev_count = use_state(|| count);
    let tooltip_hovering = use_state(|| false);
    use_effect(count, move || prev_count.set(count));
    let is_disabled = is_preview || disable_interaction;
    let is_mine = reaction.me.value() == Some(&true);
    let (channel_id, message_id) = (message.channel_id, message.id);
    let emoji = reaction.emoji.clone();
    let toggle = with!((emoji) move || {
        if is_disabled {
            return;
        }
        if is_mine {
            remove_reaction(channel_id, message_id, &emoji, None);
        } else {
            add_reaction(channel_id, message_id, &emoji);
        }
    });
    let open_menu = with!((emoji) move |event: MouseEvent| {
        let Some(id) = emoji.id.value().filter(|_| !is_disabled) else { return };
        event.prevent_default();
        event.stop_propagation();
        slots::EMOJI_MENU.call(EmojiMenu {
            emoji: id.to_string().into(),
            name: emoji.name.clone(),
            animated: emoji.animated.value() == Some(&true),
            guild: None,
            channel: None,
            message: None,
            event,
            extra: None,
        });
    });
    let name = get_emoji_name(&emoji);
    let url = use_emoji_url(&emoji, is_hovering || tooltip_hovering.get());
    let count_text = tr!("{count, plural, one {# reaction} other {# reactions}}", count = count);
    let label = if is_disabled {
        tr!("{emojiName}: {reactionCountText}", emojiName = name.clone(), reactionCountText = count_text)
    } else {
        let action = if is_mine { tr!("press to remove reaction") } else { tr!("press to add reaction") };
        tr!("{emojiName}: {reactionCountText}, {actionText}", emojiName = name.clone(), reactionCountText = count_text, actionText = action)
    };
    let is_more = count > prev_count.get();
    let (from, to) = if is_more { (-20, 20) } else { (20, -20) };
    let seconds = if accessibility().use_reduced_motion() { 0.0 } else { 0.2 };
    let button = jsx! {
        <FocusRing offset={-2} data-flx="channel.message-reactions.message-reaction-item.focus-ring">
            <button type="button" className={cx![styles::reactionButton, (is_disabled, styles::reactionButtonDisabled)]} aria-label={label}
                aria-pressed={(is_mine && !is_disabled).then_some(true)} aria-disabled={is_disabled.then_some(true)} disabled={disable_interaction}
                tabIndex={is_disabled.then_some(-1)} onClick={toggle} onContextMenu={open_menu}
                data-flx="channel.message-reactions.message-reaction-item.reaction-button.click">
                <div className={styles::reactionInner} data-flx="channel.message-reactions.message-reaction-item.reaction-inner">
                    {url.clone().map(|url| jsx! {
                        <img src={url} alt={name} loading="eager" aria-hidden={true} draggable={false} className={cx!["emoji", styles::emoji]}
                            data-flx="channel.message-reactions.message-reaction-item.emoji" />
                    })}
                    <div className={styles::countWrapper} data-flx="channel.message-reactions.message-reaction-item.count-wrapper">
                        <AnimatePresence initial={false}>
                            <motion::Div key={count.to_string()} initial={target! { "y" => from, "opacity" => 0 }}
                                animate={target! { "y" => 0, "opacity" => 1 }} exit={target! { "y" => to, "opacity" => 0 }}
                                transition={Transition::tween(seconds)} data-flx="channel.message-reactions.message-reaction-item.div">
                                {numbers::number(f64::from(count))}
                            </motion::Div>
                        </AnimatePresence>
                    </div>
                </div>
            </button>
        </FocusRing>
    };
    let class = cx![styles::reactionContainer, (is_mine, styles::reactionMe), (is_disabled, styles::reactionContainerDisabled)];
    if is_disabled {
        return jsx! { <div className={class} data-flx="channel.message-reactions.message-reaction-item.div--2">{button}</div> };
    }
    jsx! {
        <ReactionTooltip message={message} reaction={reaction} hoveredEmojiUrl={url} onTooltipHoverChange={move |over| tooltip_hovering.set(over)}>
            <div className={class} ref={hover_ref} data-flx="channel.message-reactions.message-reaction-item.div--3">{button}</div>
        </ReactionTooltip>
    }
}

#[component]
pub fn MessageReactions(message: Rc<Message>, is_preview: bool, on_popout_toggle: Option<Callback<bool>>) -> Node {
    let picker_open = use_state(|| false);
    let add_button = use_ref(|| None::<HtmlElement>);
    let return_focus = use_memo((), move || {
        let read = enclosing_message_return_focus(move || add_button.get().map(Into::into));
        ElementRef::found(add_button, move || read.call(()).map(Into::into))
    });
    let reactions = message_reactions().get_message_reactions(message.id);
    let channel_id = message.channel_id;
    let is_fixed = message.is_client_system_message();
    let newest_toggle = use_latest(move |open: bool| {
        if let Some(told) = &on_popout_toggle {
            told.call(open);
        }
    });
    let toggled = Callback::new(with!((newest_toggle) move |open: bool| {
        picker_open.set(open);
        newest_toggle.call(open);
        if !open && !rx::untracked(|| keyboard_mode().enabled()) {
            view::next_frame(move || {
                if let Some(button) = add_button.get() {
                    let _ = button.blur();
                }
            });
        }
    }));
    let is_open = picker_open.get();
    use_effect(is_open, move || {
        is_open.then(|| Cleanup::new(move || {
            newest_toggle.call(false);
        }))
    });
    let picker = with!((message) move |popout: PopoutRender| {
        let message = message.clone();
        let on_select = Callback::new(move |(emoji, _): (Rc<FlatEmoji>, bool)| {
            toggle_reaction(&message, &emoji);
            true
        });
        slots::EMOJI_PICKER.call(EmojiPick { on_select, on_close: popout.on_close, channel: Some(channel_id), as_reaction: true })
    });
    let shows_add = !reactions.is_empty() && !is_fixed && !is_preview && can_add_reactions(&message);
    jsx! {
        <div className={cx![styles::reactionsGrid, styles::uniformRows]} data-flx="channel.message-reactions.reactions-grid">
            {reactions.iter().map(|reaction| jsx! {
                <MessageReactionItem key={get_reaction_key(message.id, &reaction.emoji)} message={message.clone()} reaction={reaction.clone()}
                    isPreview={is_preview} disableInteraction={is_fixed} />
            }).collect::<Vec<_>>()}
            {shows_add.then(|| jsx! {
                <Popout render={picker} position={Placement::RIGHT_START} uniqueId={format!("emoji_picker-reactions-{}", message.id)}
                    returnFocusRef={return_focus} shouldAutoUpdate={false} animationType={PopoutAnimation::None}
                    onOpen={with!((toggled) move || toggled.call(true))} onClose={move || toggled.call(false)}>
                    <FocusRing offset={-2} data-flx="channel.message-reactions.focus-ring--2">
                        <button ref={add_button} type="button" className={cx![styles::reactionPickerButton, (is_open, styles::reactionPickerButtonActive)]}
                            aria-label={tr!(texts::ADD_REACTION)} aria-haspopup="dialog" aria-expanded={is_open}
                            data-action="message-add-reaction-button" data-flx="channel.message-reactions.add-reaction-button">
                            <SmileyIcon size={rem_from_px(20)} weight={Weight::Fill} data-flx="channel.message-reactions.smiley-icon--2" />
                        </button>
                    </FocusRing>
                </Popout>
            })}
        </div>
    }
}
