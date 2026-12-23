// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelReplyBar.tsx

use base::tr;
use css::{ChannelReplyBar as styles, InputWrapper as wrapper_styles};
use icons::{AtIcon, XCircleIcon};
use shared::confirm_modal::ConfirmModal;
use state::messaging::message_commands;
use state::notification::mention_reply_preference_utils::{
    get_reply_mention_preference_conflict, resolve_mention_reply_preference, ReplyMentionPreferenceConflict,
};
use state::slots::{self, OpenChannel};
use state::user::nickname_utils::get_nickname;
use state::{users, Channel, Message};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::i18n::Trans;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
pub fn ReplyBar(
    replying_message_object: Rc<Message>,
    should_reply_mention: bool,
    set_should_reply_mention: Callback<bool>,
    channel: Rc<Channel>,
    description_id: Option<Str>,
) -> Node {
    let message = replying_message_object;
    let guild_id = channel.guild_id;
    let is_own_message = Some(message.author.id) == users().current_user_id();
    let can_mention = !is_own_message && guild_id.is_some() && message.webhook_id.is_none();
    let should_mention = should_reply_mention && can_mention;
    let nickname = get_nickname(&message.author, guild_id, None);
    let channel_id = channel.id;
    let stop_reply = move || message_commands::stop_reply(channel_id);
    let jump = with!((message) move || {
        slots::OPEN_CHANNEL.call(OpenChannel {
            channel: message.channel_id,
            message: Some(message.id),
            back: (None, None),
            mention: false,
            shift: false,
        });
    });
    let author_id = message.author.id;
    let toggle_mention = with!((nickname) move || {
        let next = !should_mention;
        let preference = resolve_mention_reply_preference(author_id, guild_id);
        let Some(conflict) = get_reply_mention_preference_conflict(next, preference) else {
            return set_should_reply_mention.call(next);
        };
        let description = match conflict {
            ReplyMentionPreferenceConflict::PrefersMention => {
                tr!("{authorNickname} prefers to be @mentioned on replies. Send without the mention anyway?", authorNickname = &nickname)
            }
            ReplyMentionPreferenceConflict::PrefersNoMention => {
                tr!("{authorNickname} prefers replies without an @mention. Send with the mention anyway?", authorNickname = &nickname)
            }
        };
        let set = set_should_reply_mention.clone();
        modal_commands::push(move || {
            let set = set.clone();
            jsx! {
                <ConfirmModal title={tr!("Override mention preference?")} description={description.clone()}
                    primaryText={tr!("Ignore preference")}
                    onPrimary={move |_: bool| { set.call(next); None }} />
            }
        });
    });
    let mention_tooltip = if should_mention {
        tr!("Click to disable pinging the user you're replying to.")
    } else {
        tr!("Click to enable pinging the user you're replying to.")
    };
    let box_class = cx![wrapper_styles::r#box, wrapper_styles::wrapperSides, wrapper_styles::roundedTop, wrapper_styles::noBottomBorder];
    let mention_class = if should_mention { styles::mentionToggleOn } else { styles::mentionToggleOff };
    jsx! {
        <div className={box_class} data-flx="channel.reply-bar.top-border">
            <div className={wrapper_styles::barInner} style={style! { "grid-template-columns" => "1fr auto" }} data-flx="channel.reply-bar.div">
                <FocusRing offset={-2}>
                    <button type="button" className={cx![styles::text, styles::replyTargetButton]} onClick={jump}
                        aria-label={tr!("Jump to the message from {authorNickname}", authorNickname = &nickname)}
                        data-flx="channel.reply-bar.reply-target.button">
                        <span id={description_id} data-flx="channel.reply-bar.description">
                            <Trans>"Replying to "</Trans>
                            <span className={styles::authorName} data-flx="channel.reply-bar.author-name"><Trans>{nickname}</Trans></span>
                        </span>
                    </button>
                </FocusRing>
                <div className={styles::controls} data-flx="channel.reply-bar.controls">
                    {can_mention.then(|| jsx! {
                        <Tooltip text={mention_tooltip}>
                            <FocusRing offset={-2}>
                                <button type="button" className={cx![styles::mentionToggle, mention_class]} role="switch"
                                    aria-checked={if should_mention { "true" } else { "false" }}
                                    aria-label={tr!("Mention the user you're replying to")}
                                    onClick={toggle_mention} data-flx="channel.reply-bar.switch.toggle-mention">
                                    <AtIcon weight="bold" className={styles::mentionIcon} data-flx="channel.reply-bar.mention-icon" />
                                    <flx-i18n data-flx="channel.channel-reply-bar.reply-bar.flx-i18n">
                                        {if should_mention { tr!("On") } else { tr!("Off") }}
                                    </flx-i18n>
                                </button>
                            </FocusRing>
                        </Tooltip>
                    })}
                    <FocusRing offset={-2}>
                        <button type="button" className={styles::closeButton} onClick={stop_reply} aria-label={tr!("Cancel reply")}
                            data-flx="channel.reply-bar.close-button.stop-reply">
                            <XCircleIcon className={styles::closeIcon} data-flx="channel.reply-bar.close-icon" />
                        </button>
                    </FocusRing>
                </div>
            </div>
            <div className={wrapper_styles::separator} data-flx="channel.reply-bar.div--2" />
        </div>
    }
}
