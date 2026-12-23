// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/UserMessage.tsx

use super::compact_message_layout::{CompactAuthorPrefix, CompactMessageLayout};
use super::embed_render_utils::should_hide_content;
use super::failed_message_display_utils::has_styleable_message_text;
use super::message_author_info::MessageAuthorInfo;
use super::message_avatar::MessageAvatar;
use super::message_edit_content_utils::submit_edit;
use super::message_timeout_indicator::MessageTimeoutIndicator;
use super::message_username::MessageUsername;
use super::message_view_context::{MessagePreviewContext, MessageViewContextValue, MESSAGE_VIEW_CONTEXT};
use super::reply_preview::ReplyPreview;
use super::role_icon::RoleIcon;
use super::timestamp_with_tooltip::TimestampWithTooltip;
use base::constants::channel_constants::{message_flags, message_states, message_types};
use base::{texts, tr, Id};
use css::{Markup as markup, Message as styles};
use icons::{ArrowsClockwiseIcon, BellSlashIcon, EyeIcon, WarningCircleIcon};
use markdown::render::{MarkdownOptions, SpoilerSyncProvider};
use markdown::text::parse_cache::parse_markdown_content;
use markdown::{MarkdownContext, SafeMarkdown};
use shared::messaging::message_copy_text_utils::{build_message_content_copy_text, CopyContext};
use shared::user_tag::{UserTag, UserTagVariant};
use state::app::i18n_display_constants::SILENT_MENTION;
use state::forum::forum_channel_utils::is_original_poster;
use state::messaging::message_commands;
use state::messaging::message_retry_utils::retry_failed_message;
use state::slots::{self, EditingMessageInput, MessageParts, PreviewPlace};
use state::user::date_formatting::get_relative_date_string;
use state::user::nickname_utils::get_display_name;
use state::{guild_members, guilds, message_edit, users, GuildMember, Message, User};
use std::rc::Rc;
use ui::{Tooltip, Trans};
use ui_base::accessibility::accessibility;
use view::prelude::*;

/// "(edited)", with the time of it once the server has it.
fn edited_mark(message: &Message, flx: [&'static str; 2]) -> Node {
    let label = |flx: &'static str| jsx!(<span className={styles::editedLabel} data-flx={flx}>" "{tr!("(edited)")}</span>);
    if message.is_editing() {
        return label(flx[0]);
    }
    message.edited_timestamp.map_or(Node::Empty, |date| {
        jsx!(<TimestampWithTooltip date={date} className={styles::editedTimestamp}>{label(flx[1])}</TimestampWithTooltip>)
    })
}

/// `RelayUnavailableBody`: words in place of a text that cannot be decrypted.
fn relay_unavailable_body(message: &Rc<Message>, inline: bool) -> Node {
    jsx!(<>{slots::RELAY_UNAVAILABLE_BODY.call((message.clone(), inline))}" "</>)
}

/// Everything the three ways to draw a message need of it.
struct Drawn {
    shown: MessageViewContextValue,
    author: Rc<User>,
    guild: Option<Id>,
    member: Option<Rc<GuildMember>>,
    options: MarkdownOptions,
    copy_text: Str,
    jump_heading: Node,
}

impl Drawn {
    /// `getDisplayedContent`
    fn markdown(&self) -> Node {
        let message = &self.shown.message;
        let content = if message.is_crosspost_source_deleted() {
            tr!("[Original message deleted]")
        } else {
            message.content.clone()
        };
        jsx!(<SafeMarkdown content={content} options={self.options.clone()} />)
    }

    /// The block a copied message is read from, with what else stands in it.
    fn text_block(&self, flx: &'static str, more: Node) -> Node {
        let copied = Some(self.copy_text.clone()).filter(|text| !text.is_empty());
        jsx! {
            <div className={markup::markup} data-search-highlight-scope="message" data-flx={flx}
                data-message-copy-block={copied.is_some().then_some("true")} data-message-copy-text={copied}>
                {self.markdown()}
                {more}
            </div>
        }
    }

    fn username(&self) -> Node {
        let overrides = self.shown.preview_overrides.clone().unwrap_or_default();
        jsx! {
            <MessageUsername user={&self.author} message={&self.shown.message} guildId={self.guild} member={self.member.clone()}
                className={styles::messageUsername} previewColor={overrides.username_color} previewName={overrides.display_name} />
        }
    }

    fn avatar(&self) -> Node {
        jsx! {
            <MessageAvatar user={&self.author} message={&self.shown.message} guildId={self.guild} size={40}
                className={styles::messageAvatar} isHovering={self.shown.is_hovering} />
        }
    }

    /// `<h3>`, or `<div>` when the heading is the one that leads to the message.
    fn author_heading(&self, flx: &'static str, content: Node) -> Node {
        if self.shown.on_heading_activate.is_some() {
            jsx!(<div className={styles::messageAuthorInfo} data-flx={flx}>{content}</div>)
        } else {
            jsx!(<h3 className={styles::messageAuthorInfo} data-flx={flx}>{content}</h3>)
        }
    }

    fn timestamp(&self, dash_flx: &'static str) -> Node {
        let message = &self.shown.message;
        jsx! {
            <>
                <TimestampWithTooltip date={message.timestamp} className={styles::messageTimestamp}>
                    <span className={styles::authorDashSeparator} aria-hidden="true" data-flx={dash_flx}>" \u{2014} "</span>
                    {get_relative_date_string(message.timestamp)}
                </TimestampWithTooltip>
                {slots::RELAY_PROTECTION_MARK.call(message.clone())}
                " "
            </>
        }
    }

    fn attachments(&self) -> Node {
        let shown = &self.shown;
        slots::MESSAGE_ATTACHMENTS.call(MessageParts {
            channel: shown.channel.clone(),
            message: shown.message.clone(),
            is_hovering: shown.is_hovering,
            message_display_compact: shown.message_display_compact,
            preview: shown.preview_context.map(|place| match place {
                MessagePreviewContext::Settings => PreviewPlace::Settings,
                MessagePreviewContext::ListPopout => PreviewPlace::ListPopout,
            }),
            suppress_message_actions: shown.suppress_message_actions,
            handle_delete: shown.handle_delete.clone(),
            on_popout_toggle: shown.on_popout_toggle.clone(),
        })
    }

    fn poll(&self) -> Node {
        let message = &self.shown.message;
        message.poll.as_ref().map_or(Node::Empty, |_| slots::MESSAGE_POLL.call(message.clone()))
    }

    fn reply(&self) -> Node {
        let shown = &self.shown;
        let is_reply = |reference: &base::wire::MessageReference| reference.r#type.value() == Some(&0);
        if !shown.message.message_reference.as_ref().is_some_and(is_reply) || shown.message.is_crosspost_copy() {
            return Node::Empty;
        }
        jsx! {
            <ReplyPreview message={&shown.message} channelId={shown.channel.id} guildId={shown.channel.guild_id}
                messageDisplayCompact={shown.message_display_compact} />
        }
    }

    /// The words of the window itself, which only this person sees.
    fn client_system(&self) -> Node {
        let message = &self.shown.message;
        let (channel_id, message_id) = (message.channel_id, message.id);
        let dismiss = move |_: MouseEvent| message_commands::delete_optimistic(channel_id, message_id);
        let row = jsx! {
            <span className={styles::messageAuthorRow} data-flx="channel.user-message.message-author-row">
                <span className={styles::messageAuthorPart} data-flx="channel.user-message.message-author-part">
                    {self.username()}
                    <UserTag className={styles::userTagOffset} system={self.author.system}
                        data-flx="channel.user-message.user-tag-offset" />
                </span>
                {self.timestamp("channel.user-message.author-dash-separator")}
            </span>
        };
        jsx! {
            <>
                <div className={styles::messageContent} data-flx="channel.user-message.message-content">
                    {self.jump_heading.clone()}
                    {self.author_heading("channel.user-message.message-author-info", row)}
                    <div className={styles::messageText} data-flx="channel.user-message.message-text">
                        {self.text_block("channel.user-message.div", Node::Empty)}
                        <div className={styles::systemMessageContainer} data-flx="channel.user-message.system-message-container">
                            <EyeIcon className={styles::systemMessageIcon} data-flx="channel.user-message.system-message-icon" />
                            <div data-flx="channel.user-message.div--2">
                                <Trans>{tr!("Only you can see this message. ")}</Trans>
                                <button type="button" className={styles::systemMessageDismissButton} onClick={dismiss}
                                    data-flx="channel.user-message.system-message-dismiss-button.dismiss-system-message">
                                    <Trans>{tr!("Dismiss")}</Trans>
                                </button>
                            </div>
                        </div>
                    </div>
                </div>
                <div className={styles::messageGutterLeft} data-flx="channel.user-message.message-gutter-left" />
                {self.avatar()}
                <div className={styles::messageGutterRight} data-flx="channel.user-message.message-gutter-right" />
                <div className={styles::container} data-flx="channel.user-message.container">
                    {self.poll()}
                    {self.attachments()}
                </div>
            </>
        }
    }

    fn heading(&self) -> Node {
        let message = &self.shown.message;
        let copy = message.is_crosspost_copy();
        let icon_role = match self.shown.preview_overrides.as_ref().and_then(|overrides| overrides.icon_role.clone()) {
            Some(chosen) => chosen,
            None => self.member.as_ref().and_then(|member| member.icon_role()),
        };
        let content = jsx! {
            <>
                <span className={styles::messageAuthorRow} data-flx="channel.user-message.message-author-row--2">
                    <span className={styles::messageAuthorPart} data-flx="channel.user-message.message-author-part--2">
                        <MessageTimeoutIndicator guildId={message.guild_id} userId={self.author.id} />
                        <span className={styles::messageAuthorName} data-flx="channel.user-message.message-author-name">
                            {self.username()}
                            {icon_role.map(|role| jsx!(<RoleIcon role={role} size={20} className={styles::messageRoleIcon} />))}
                        </span>
                        {(self.author.bot || copy).then(|| jsx! {
                            <UserTag className={styles::userTagOffset} system={self.author.system}
                                variant={copy.then_some(UserTagVariant::Community)} data-flx="channel.user-message.user-tag-offset--2" />
                        })}
                        {is_original_poster(message.channel_id, self.author.id).then(|| jsx! {
                            <UserTag className={styles::userTagOffset} variant={UserTagVariant::Op}
                                data-flx="channel.user-message.user-tag-offset--op1" />
                        })}
                    </span>
                    {self.timestamp("channel.user-message.author-dash-separator--2")}
                </span>
                {message.has_flag(message_flags::SUPPRESS_NOTIFICATIONS).then(|| jsx! {
                    <Tooltip text={tr!("This was a {silentMention} message.", silentMention = SILENT_MENTION)}>
                        <BellSlashIcon weight="fill" className={styles::silentMessageIcon}
                            data-flx="channel.user-message.silent-message-icon" />
                    </Tooltip>
                })}
            </>
        };
        self.author_heading("channel.user-message.message-author-info--2", content)
    }

    fn failed_footer(&self) -> Node {
        let failed = self.shown.message.clone();
        let can_retry = self.shown.preview_context.is_none() && failed.nonce.as_ref().is_some_and(|nonce| !nonce.is_empty());
        let retry = move |event: MouseEvent| {
            event.prevent_default();
            event.stop_propagation();
            retry_failed_message(&failed);
        };
        jsx! {
            <div className={styles::failedFooter} data-flx="channel.user-message.render-failed-footer.failed-footer">
                <div className={styles::failedFooterMessage} data-flx="channel.user-message.render-failed-footer.failed-footer-message">
                    <WarningCircleIcon weight="fill" className={styles::failedFooterIcon}
                        data-flx="channel.user-message.render-failed-footer.failed-footer-icon" />
                    <span className={styles::failedFooterLabel}
                        data-flx="channel.user-message.render-failed-footer.failed-footer-label">
                        {tr!("Failed to send message.")}
                    </span>
                </div>
                {can_retry.then(|| jsx! {
                    <button type="button" className={styles::failedRetryButton} onClick={retry}
                        data-flx="channel.user-message.render-failed-footer.failed-retry-button.retry-failed-message">
                        <ArrowsClockwiseIcon weight="bold" className={styles::failedRetryIcon}
                            data-flx="channel.user-message.render-failed-footer.failed-retry-icon" />
                        <span data-flx="channel.user-message.render-failed-footer.span">{tr!(texts::TRY_AGAIN)}</span>
                    </button>
                })}
            </div>
        }
    }

    fn author_prefix(&self) -> Node {
        jsx! {
            <CompactAuthorPrefix message={&self.shown.message} author={&self.author} guildId={self.guild}
                member={self.member.clone()} showAvatar={accessibility().show_user_avatars_in_compact_mode()} showTimeoutIndicator
                isHovering={self.shown.is_hovering} previewOverrides={self.shown.preview_overrides.clone()} />
        }
    }
}

/// `jumpHeading`: read by a screen reader only, and leads to the message.
fn jump_heading(shown: &MessageViewContextValue) -> Node {
    let Some(activate) = shown.on_heading_activate.clone() else { return Node::Empty };
    let message = &shown.message;
    let display_name = shown.preview_overrides.as_ref().and_then(|overrides| overrides.display_name.clone());
    let label = tr!(
        "Jump to message from {displayName}, sent {formattedDate}",
        displayName = display_name.unwrap_or_else(|| get_display_name(&message.author)),
        formattedDate = get_relative_date_string(message.timestamp)
    );
    jsx! {
        <h3 className={styles::jumpHeading} data-flx="channel.user-message.jump-heading">
            <button type="button" tabIndex={-1} className={styles::jumpHeadingButton} onClick={move |_: MouseEvent| activate.run()}
                data-flx="channel.user-message.jump-heading-button.heading-activate">
                {label}
            </button>
        </h3>
    }
}

/// What somebody wrote, with who and when, in either layout.
#[component]
pub fn UserMessage() -> Node {
    let Some(shown) = use_context(&MESSAGE_VIEW_CONTEXT) else { return Node::Empty };
    let MessageViewContextValue { message, channel, should_group, preview_context, .. } = shown.clone();
    let handle_delete = shown.handle_delete.clone();
    let on_submit = use_latest(with!((message, channel, handle_delete) move |content: Str| {
        submit_edit(&message, &channel, &content, &handle_delete);
    }));
    let is_editing = message_edit().is_editing(message.channel_id, message.id);
    let author = users().get_user(message.author.id).filter(|_| message.webhook_id.is_none());
    let author = author.unwrap_or_else(|| message.author.clone());
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id)).map(|guild| guild.id);
    let nodes = parse_markdown_content(&message.content, MarkdownContext::StandardWithJumbo);
    let copy_text = use_memo((message.content.clone(), message.id, message.channel_id, message.mention_channels.clone()), || {
        let context =
            CopyContext { channel_id: message.channel_id, mention_channels: Some(message.mention_channels.clone()) };
        Str::from(build_message_content_copy_text(&nodes, &context))
    });
    let drawn = Drawn {
        guild,
        member: guild.and_then(|guild| guild_members().get_member(guild, author.id)),
        author,
        options: MarkdownOptions {
            message_id: Some(message.id),
            channel_id: Some(message.channel_id),
            mention_channels: Rc::new(message.mention_channels.to_vec()),
            ..MarkdownOptions::of(MarkdownContext::StandardWithJumbo)
        },
        copy_text,
        jump_heading: jump_heading(&shown),
        shown,
    };
    if message.kind == message_types::CLIENT_SYSTEM && message.author.id == Id(0) {
        return jsx!(<SpoilerSyncProvider>{drawn.client_system()}</SpoilerSyncProvider>);
    }
    let hides_content = should_hide_content(&message, &nodes);
    let has_styleable_text = has_styleable_message_text(&nodes);
    let has_failed = message.state == message_states::FAILED;
    let state_class = if has_failed {
        (!hides_content && has_styleable_text).then_some(styles::messageFailed)
    } else if message.state == message_states::SENT {
        Some(styles::messageSent)
    } else {
        (message.state == message_states::SENDING).then_some(styles::messageSending)
    };
    let failed_footer =
        if has_failed && (hides_content || !has_styleable_text) { drawn.failed_footer() } else { Node::Empty };
    let is_edited = message.edited_timestamp.is_some() || message.is_editing();
    let editing_input = || {
        let channel_id = message.channel_id;
        slots::EDITING_MESSAGE_INPUT.call(EditingMessageInput {
            channel: channel.clone(),
            message: message.clone(),
            on_cancel: Callback::new(move |()| message_commands::stop_edit(channel_id)),
            on_submit: on_submit.clone(),
        })
    };
    let shows_editing_input = is_editing && preview_context.is_none();
    if drawn.shown.message_display_compact {
        let body = if shows_editing_input {
            jsx! {
                <div className={cx![markup::markup, styles::compactInlineContent]} data-flx="channel.user-message.compact-inline-content"
                    data-compact-markdown="true">
                    {drawn.author_prefix()}
                    {editing_input()}
                </div>
            }
        } else {
            jsx! {
                <div className={cx![markup::markup, styles::compactInlineContent, state_class]} data-search-highlight-scope="message"
                    data-flx="channel.user-message.compact-inline-content--2" data-compact-markdown="true">
                    {drawn.author_prefix()}
                    {(!hides_content).then(|| jsx! {
                        <span className={styles::compactMessageText} data-flx="channel.user-message.compact-message-text">
                            {drawn.markdown()}
                            {relay_unavailable_body(&message, true)}
                        </span>
                    })}
                    {is_edited.then(|| {
                        edited_mark(&message, ["channel.user-message.edited-label", "channel.user-message.edited-label--2"])
                    })}
                </div>
            }
        };
        return jsx! {
            <SpoilerSyncProvider>
                {drawn.reply()}
                <CompactMessageLayout message={&message} shouldGroup={should_group}>{body}</CompactMessageLayout>
                <div className={styles::container} data-flx="channel.user-message.container--2">
                    {drawn.poll()}
                    {drawn.attachments()}
                    {failed_footer}
                </div>
            </SpoilerSyncProvider>
        };
    }
    let has_text_row = (!message.content.is_empty() || is_editing) && (!hides_content || is_editing);
    let message_content = || {
        if shows_editing_input {
            return editing_input();
        }
        if hides_content {
            return Node::Empty;
        }
        let edited = if is_edited {
            edited_mark(
                &message,
                [
                    "channel.user-message.render-message-content.edited-label",
                    "channel.user-message.render-message-content.edited-label--2",
                ],
            )
        } else {
            Node::Empty
        };
        drawn.text_block("channel.user-message.render-message-content.div", edited)
    };
    jsx! {
        <SpoilerSyncProvider>
            {drawn.reply()}
            {has_text_row.then(|| jsx! {
                <div className={styles::messageContent} data-flx="channel.user-message.message-content--2">
                    {(!should_group).then(|| drawn.jump_heading.clone())}
                    {(!should_group).then(|| drawn.heading())}
                    <div className={cx![styles::messageText, state_class]} data-flx="channel.user-message.message-text--2">
                        {message_content()}
                    </div>
                </div>
            })}
            {should_group.then(|| jsx!(<MessageAuthorInfo message={&message} />))}
            {(!should_group).then(|| jsx! {
                <>
                    <div className={styles::messageGutterLeft} data-flx="channel.user-message.message-gutter-left--2" />
                    {drawn.avatar()}
                    <div className={styles::messageGutterRight} data-flx="channel.user-message.message-gutter-right--2" />
                </>
            })}
            <div className={styles::container} data-flx="channel.user-message.container--3">
                {(!has_text_row && !should_group).then(|| drawn.jump_heading.clone())}
                {(!has_text_row && !should_group).then(|| drawn.heading())}
                {if is_editing { " ".into_node() } else { relay_unavailable_body(&message, false) }}
                {(hides_content && !is_editing && !message.content.is_empty() && is_edited).then(|| {
                    edited_mark(&message, ["channel.user-message.edited-label--3", "channel.user-message.edited-label--4"])
                })}
                {drawn.poll()}
                {drawn.attachments()}
                {(message.content.is_empty() && !is_editing && is_edited).then(|| {
                    edited_mark(&message, ["channel.user-message.edited-label--5", "channel.user-message.edited-label--6"])
                })}
                {failed_footer}
            </div>
        </SpoilerSyncProvider>
    }
}
