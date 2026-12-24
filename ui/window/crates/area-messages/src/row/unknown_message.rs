// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/UnknownMessage.tsx

use super::compact_message_layout::{CompactAuthorPrefix, CompactMessageLayout};
use super::message_avatar::MessageAvatar;
use super::message_username::MessageUsername;
use super::message_view_context::MESSAGE_VIEW_CONTEXT;
use shared::timestamp_with_tooltip::TimestampWithTooltip;
use base::tr;
use css::{Markup as markup, Message as styles};
use icons::WarningCircleIcon;
use shared::user_tag::UserTag;
use state::user::date_formatting::get_relative_date_string;
use state::{guild_members, guilds, runtime_config, users};
use view::prelude::*;

/// A kind of message that this window does not know.
#[component]
pub fn UnknownMessage() -> Node {
    let Some(shown) = use_context(&MESSAGE_VIEW_CONTEXT) else { return Node::Empty };
    let message = shown.message;
    let author = users().get_user(message.author.id).filter(|_| message.webhook_id.is_none());
    let author = author.unwrap_or_else(|| message.author.clone());
    let guild = shown.channel.guild_id.and_then(|id| guilds().get_guild(id)).map(|guild| guild.id);
    let member = guild.and_then(|guild| guild_members().get_member(guild, author.id));
    let text = tr!("Update {productName} to view this message.", productName = runtime_config().product_name());
    let warning = |suffix: &str| {
        jsx! {
            <div className={styles::unknownMessageWarning} data-flx={format!("channel.unknown-message.unknown-message-warning{suffix}")}>
                <WarningCircleIcon size={16} weight="fill" data-flx={format!("channel.unknown-message.warning-circle-icon{suffix}")} />
                <span data-flx={format!("channel.unknown-message.span{suffix}")}>{text}</span>
            </div>
        }
    };
    if shown.message_display_compact {
        return jsx! {
            <CompactMessageLayout message={&message} shouldGroup={shown.should_group}>
                <div className={cx![markup::markup, styles::compactInlineContent, styles::unknownMessageCompactContent]}
                    data-flx="channel.unknown-message.compact-inline-content" data-compact-markdown="true">
                    <CompactAuthorPrefix message={&message} author={author} guildId={guild} member={member}
                        isHovering={shown.is_hovering} previewOverrides={shown.preview_overrides} />
                    {warning("")}
                </div>
            </CompactMessageLayout>
        };
    }
    let overrides = shown.preview_overrides.unwrap_or_default();
    jsx! {
        <>
            {(!shown.should_group).then(|| jsx! {
                <>
                    <div className={styles::messageGutterLeft} data-flx="channel.unknown-message.message-gutter-left" />
                    <MessageAvatar user={&author} message={&message} guildId={guild} size={40} className={styles::messageAvatar}
                        isHovering={shown.is_hovering} />
                    <div className={styles::messageGutterRight} data-flx="channel.unknown-message.message-gutter-right" />
                </>
            })}
            <div className={styles::messageContent} data-flx="channel.unknown-message.message-content">
                <h3 className={styles::messageAuthorInfo} data-flx="channel.unknown-message.message-author-info">
                    <span className={styles::messageAuthorRow} data-flx="channel.unknown-message.message-author-row">
                        <span className={styles::messageAuthorPart} data-flx="channel.unknown-message.message-author-part">
                            <MessageUsername user={&author} message={&message} guildId={guild} member={member}
                                className={styles::messageUsername} previewColor={overrides.username_color}
                                previewName={overrides.display_name} />
                            {author.bot.then(|| jsx!(<UserTag className={styles::userTagOffset} system={author.system}
                                data-flx="channel.unknown-message.user-tag-offset" />))}
                        </span>
                        <span aria-hidden="true" className={styles::authorDashSeparator}
                            data-flx="channel.unknown-message.author-dash-separator">" \u{2014} "</span>
                        <TimestampWithTooltip date={message.timestamp} className={styles::messageTimestamp}>
                            {get_relative_date_string(message.timestamp)}
                        </TimestampWithTooltip>
                    </span>
                </h3>
                <div className={styles::messageText} data-flx="channel.unknown-message.message-text">{warning("--2")}</div>
            </div>
        </>
    }
}
