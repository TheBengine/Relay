// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SystemMessage.tsx and SystemMessageUsername.tsx

use super::author_popout::author_popout;
use shared::timestamp_with_tooltip::TimestampWithTooltip;
use base::Id;
use css::Message as styles;
use icons::{Icon, IconRef, Weight};
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use state::slots::{self, AuthorPopout};
use state::user::date_formatting::{get_formatted_time, get_relative_date_string};
use state::user::nickname_utils::get_nickname;
use state::{channels, guild_members, guilds, user_settings, users, Channel, Message, User};
use std::rc::Rc;
use view::prelude::*;

/// `useSystemMessageData`; `None`: its channel is gone, and nothing is drawn.
pub struct SystemMessageData {
    pub author: Rc<User>,
    pub channel: Rc<Channel>,
    pub guild: Option<Id>,
}

pub fn system_message_data(message: &Message) -> Option<SystemMessageData> {
    let channel = channels().get_channel(message.channel_id)?;
    let author = users().get_user(message.author.id).unwrap_or_else(|| message.author.clone());
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id)).map(|guild| guild.id);
    Some(SystemMessageData { author, channel, guild })
}

/// Something that happened, in one line behind an icon.
#[component]
pub fn SystemMessage(
    icon: IconRef,
    icon_weight: Weight,
    icon_class_name: Option<Str>,
    message: Rc<Message>,
    message_content: Node,
    additional_content: Option<Node>,
    /// The time without its day.
    time_only: bool,
) -> Node {
    let compact = user_settings().get_message_display_compact();
    let formatted_date =
        if compact || time_only { get_formatted_time(message.timestamp) } else { get_relative_date_string(message.timestamp) };
    let shows_reactions = user_settings().render_reactions() && !message.reactions().is_empty();
    let icon = |flx: &'static str| {
        let class_name = cx![styles::systemMessageIconSvg, icon_class_name.clone()];
        jsx!(<Icon icon={icon} weight={icon_weight} className={class_name} data-flx={flx} />)
    };
    let more = |suffix: &str| {
        let reactions = shows_reactions.then(|| jsx! {
            <div className={styles::container} data-flx={format!("channel.system-message.container{suffix}")}>
                {slots::MESSAGE_REACTIONS.call(slots::MessageReactionsShown {
                    message: message.clone(),
                    is_preview: false,
                    on_popout_toggle: None,
                })}
            </div>
        });
        let additional = additional_content.clone().map(|content| jsx! {
            <div className={styles::container} data-flx={format!("channel.system-message.additional-content{suffix}")}>{content}</div>
        });
        jsx!(<>{additional}{reactions}</>)
    };
    if compact {
        return jsx! {
            <div className={styles::systemMessageCompactContent} data-flx="channel.system-message.system-message-compact-content">
                <TimestampWithTooltip date={message.timestamp} className={styles::messageTimestampCompact}>
                    {formatted_date}
                </TimestampWithTooltip>
                <div className={styles::systemMessageIconCompact} data-flx="channel.system-message.system-message-icon-compact">
                    {icon("channel.system-message.system-message-icon-svg")}
                </div>
                <div className={styles::systemMessageContentWrapper} data-flx="channel.system-message.system-message-content-wrapper">
                    <div className={styles::systemMessageContent} data-search-highlight-scope="message"
                        data-flx="channel.system-message.system-message-content">
                        {message_content}
                    </div>
                    {more("")}
                </div>
            </div>
        };
    }
    jsx! {
        <>
            <div className={styles::messageGutterLeft} data-flx="channel.system-message.message-gutter-left" />
            <div className={styles::systemMessageIconWrapper} data-flx="channel.system-message.system-message-icon-wrapper">
                {icon("channel.system-message.system-message-icon-svg--2")}
            </div>
            <div className={styles::messageGutterRight} data-flx="channel.system-message.message-gutter-right" />
            <div className={styles::systemMessageContent} data-flx="channel.system-message.system-message-content--2">
                <span data-search-highlight-scope="message" data-flx="channel.system-message.span">{message_content}</span>
                " "
                <TimestampWithTooltip date={message.timestamp}
                    className={cx![styles::messageTimestamp, styles::systemMessageTimestamp]}>
                    {formatted_date}
                </TimestampWithTooltip>
            </div>
            {more("--2")}
        </>
    }
}

#[component]
pub fn SystemMessageUsername(author: Rc<User>, guild_id: Option<Id>, message: Rc<Message>) -> Node {
    let element = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(element, true);
    let member = guild_id.and_then(|guild| guild_members().get_member(guild, author.id));
    let child = jsx! {
        <span className={cx![styles::systemMessageLink, context_menu_open.then_some(styles::contextMenuUnderline)]} role="button"
            tabIndex={-1} style={style! { "color" => member.and_then(|member| member.color_string()) }}
            data-user-id={author.id.to_string()} data-guild-id={guild_id.map(|id| id.to_string())} ref={element}
            data-flx="channel.system-message-username.system-message-link">
            {get_nickname(&author, guild_id, None)}
        </span>
    };
    author_popout(AuthorPopout {
        user: author,
        webhook: None,
        guild: guild_id,
        channel: Some(message.channel_id),
        message: Some(message),
        on_toggle: None,
        child,
    })
}
