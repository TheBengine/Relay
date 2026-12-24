// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ReplyPreview.tsx

use super::author_popout::author_popout;
use super::message_view_context::use_is_message_revealed;
use super::message_grouping_utils::is_user_marked_as_spammer;
use base::{tr, Id};
use css::{DirectionalIcons, Markup as markup, Message as styles};
use icons::ArrowBendUpLeftIcon;
use markdown::render::MarkdownOptions;
use markdown::{MarkdownContext, SafeMarkdown};
use shared::avatars::Avatar;
use shared::messaging::message_navigator::{go_to_message, MessageJumpOptions};
use state::messaging::message_references::MessageReferenceState;
use state::slots::AuthorPopout;
use state::user::nickname_utils::get_nickname;
use state::{guild_members, message_references, users, Message};
use std::rc::Rc;
use ui::FocusRing;
use ui_base::state::keyboard_mode;
use view::prelude::*;

fn icon(suffix: &str) -> Node {
    jsx! {
        <div className={styles::repliedIconContainer} data-flx={format!("channel.reply-preview.replied-icon-container{suffix}")}>
            <ArrowBendUpLeftIcon weight="bold" className={cx![DirectionalIcons::mirrored, styles::repliedIcon]}
                data-flx={format!("channel.reply-preview.replied-icon{suffix}")} />
        </div>
    }
}

/// The line above a message that says what it answers.
#[component]
pub fn ReplyPreview(message: Rc<Message>, channel_id: Id, guild_id: Option<Id>, message_display_compact: bool) -> Node {
    let is_message_revealed = use_is_message_revealed();
    let Some(reference) = message.message_reference.clone().filter(|_| !message.is_crosspost_copy()) else {
        return Node::Empty;
    };
    let referenced_id = reference.message_id.cloned();
    let jump: Rc<dyn Fn()> = Rc::new({
        let (channel, back) = (reference.channel_id, (message.channel_id, message.id));
        move || {
            if let Some(id) = referenced_id {
                let (channel_id, message_id) = back;
                let back = MessageJumpOptions { return_channel_id: Some(channel_id), return_to_message_id: Some(message_id), ..Default::default() };
                go_to_message(channel, id, back);
            }
        }
    });
    let on_click = with!((jump) move |_: MouseEvent| jump());
    let on_key_down = move |event: KeyboardEvent| {
        if matches!(event.key().as_str(), "Enter" | " ") {
            event.prevent_default();
            jump();
        }
    };
    let class_name = cx![styles::repliedMessage, message_display_compact.then_some(styles::repliedMessageCompact)];
    let preview_class = cx![styles::repliedTextPreview, styles::unstyled];
    let resolution = referenced_id.map_or(MessageReferenceState::NotLoaded, |id| {
        message_references().get_message_reference(reference.channel_id, id)
    });
    let referenced = match resolution {
        MessageReferenceState::Loaded(referenced) => referenced,
        MessageReferenceState::Deleted => {
            return jsx! {
                <div className={class_name} data-message-copy-hidden="true" data-flx="channel.reply-preview.replied-message"
                    data-flx-reference-state="DELETED">
                    {icon("")}
                    <div className={preview_class} data-flx="channel.reply-preview.replied-text-preview.deleted">
                        <span className={styles::repliedItalic} data-flx="channel.reply-preview.replied-italic">
                            {tr!("Original message was deleted")}
                        </span>
                    </div>
                </div>
            };
        }
        MessageReferenceState::NotLoaded => {
            return jsx! {
                <div className={class_name} data-message-copy-hidden="true" data-flx="channel.reply-preview.replied-message"
                    data-flx-reference-state="NOT_LOADED">
                    {icon("")}
                    <FocusRing offset={-2}>
                        <button type="button" className={preview_class} onClick={on_click} tabIndex={0} onKeyDown={on_key_down}
                            data-flx="channel.reply-preview.replied-text-preview.not-loaded">
                            <span className={styles::repliedItalic} data-flx="channel.reply-preview.replied-italic--2">
                                {tr!("Original message failed to load")}
                            </span>
                        </button>
                    </FocusRing>
                </div>
            };
        }
    };
    let author = referenced.author.clone();
    let is_spammer = Some(author.id) != users().current_user_id() && is_user_marked_as_spammer(&author);
    let hidden_reply_reason = if !(referenced.is_blocked() || is_spammer) || is_message_revealed(&referenced) {
        None
    } else if referenced.is_blocked() {
        Some(tr!("Reply hidden because the original author is blocked."))
    } else {
        Some(tr!("Reply hidden because the original author is marked as a spammer."))
    };
    if let Some(reason) = hidden_reply_reason {
        return jsx! {
            <div className={class_name} data-message-copy-hidden="true" data-flx="channel.reply-preview.replied-message--2">
                {icon("--2")}
                <button type="button" disabled className={preview_class} tabIndex={-1}
                    data-flx="channel.reply-preview.replied-text-preview.button--2">
                    <span className={cx![styles::repliedTextContent, styles::repliedItalic]}
                        data-flx="channel.reply-preview.replied-text-content">{reason}</span>
                </button>
            </div>
        };
    }
    let snapshot = message_snapshot(&referenced);
    let (preview_content, mention_channels) = match &snapshot {
        Some(snapshot) => (snapshot.content.clone(), snapshot.mention_channels.cloned().unwrap_or_default()),
        None => (referenced.content.clone(), referenced.mention_channels.to_vec()),
    };
    let guild = guild_id.or(message.guild_id).or(reference.guild_id.cloned());
    let popout = |child: Node| {
        author_popout(AuthorPopout {
            user: author.clone(),
            webhook: referenced.webhook_id,
            guild,
            channel: Some(channel_id),
            message: Some(referenced.clone()),
            on_toggle: None,
            child,
        })
    };
    let (user_attr, guild_attr) = (author.id.to_string(), guild.map(|id| id.to_string()));
    let start = if message_display_compact {
        icon("--3")
    } else {
        popout(jsx! {
            <Avatar user={&author} size={16} className={styles::repliedAvatar} guildId={guild} data-user-id={user_attr.clone()}
                data-guild-id={guild_attr.clone()} data-flx="channel.reply-preview.replied-avatar" />
        })
    };
    let color = guild.and_then(|guild| guild_members().get_member(guild, author.id)).and_then(|member| member.color_string());
    let is_mentioned = message.mentions.iter().any(|mention| mention.id == author.id);
    let name = format!("{}{}", if is_mentioned { "@" } else { "" }, get_nickname(&author, guild, None));
    let username = popout(jsx! {
        <FocusRing offset={-2}>
            <span className={styles::repliedUsername} style={style! { "--replied-username-color" => color }} data-user-id={user_attr}
                data-guild-id={guild_attr} role="button" tabIndex={keyboard_mode().enabled().then_some(0)}
                data-flx="channel.reply-preview.replied-username">
                {name}
            </span>
        </FocusRing>
    });
    let text = if preview_content.is_empty() {
        jsx! {
            <span className={cx![styles::repliedTextContent, styles::repliedItalic]}
                data-flx="channel.reply-preview.replied-text-content--3">
                {tr!("Message contains attached media")}
            </span>
        }
    } else {
        let options = MarkdownOptions {
            message_id: Some(referenced.id),
            channel_id: Some(channel_id),
            disable_interactions: true,
            mention_channels: Rc::new(mention_channels),
            ..MarkdownOptions::of(MarkdownContext::RestrictedInlineReply)
        };
        jsx! {
            <span className={cx![styles::repliedTextContent, markup::markup]}
                data-flx="channel.reply-preview.replied-text-content--2">
                <SafeMarkdown content={preview_content} options={options} />
            </span>
        }
    };
    jsx! {
        <div className={class_name} data-message-copy-hidden="true" data-flx="channel.reply-preview.replied-message--3">
            {start}
            {username}
            <FocusRing offset={-2}>
                <button type="button" className={preview_class} dir="auto" onClick={on_click} tabIndex={0} onKeyDown={on_key_down}
                    data-flx="channel.reply-preview.replied-text-preview.jump-to-replied-message.button">
                    {text}
                </button>
            </FocusRing>
        </div>
    }
}

/// The message that was forwarded, when nothing was written to it.
fn message_snapshot(message: &Message) -> Option<base::wire::MessageSnapshot> {
    message.message_snapshots.as_ref().filter(|_| message.content.is_empty())?.first().cloned()
}
