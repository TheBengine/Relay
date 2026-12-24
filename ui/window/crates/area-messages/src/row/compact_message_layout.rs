// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/CompactMessageLayout.tsx

use super::message_avatar::MessageAvatar;
use super::message_timeout_indicator::MessageTimeoutIndicator;
use super::message_username::MessageUsername;
use super::message_view_context::MessagePreviewOverrides;
use super::role_icon::RoleIcon;
use shared::timestamp_with_tooltip::TimestampWithTooltip;
use base::Id;
use css::Message as styles;
use shared::user_tag::{UserTag, UserTagVariant};
use state::forum::forum_channel_utils::is_original_poster;
use state::user::date_formatting::get_formatted_time;
use state::{GuildMember, Message, User};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;

const COMPACT_TIMESTAMP_WIDTH_CSS_VARIABLE: &str = "--message-compact-measured-timestamp-width";
const COMPACT_MESSAGE_SELECTOR: &str = "[data-flx-compact=\"true\"]";

fn use_measured_compact_timestamp_width() -> Ref<Option<HtmlElement>> {
    let timestamp = use_ref(|| None::<HtmlElement>);
    use_layout_effect((), move || {
        let timestamp = timestamp.get()?;
        let message = timestamp.closest(COMPACT_MESSAGE_SELECTOR).ok()??.dyn_into::<HtmlElement>().ok()?;
        let last_width = RefCell::new(String::new());
        let update_width: Rc<dyn Fn()> = Rc::new(with!((timestamp, message) move || {
            let width = timestamp.get_bounding_client_rect().width();
            let next = if width > 0.0 { format!("{width:.2}px") } else { String::new() };
            if *last_width.borrow() == next {
                return;
            }
            let style = message.style();
            let _ = if next.is_empty() {
                style.remove_property(COMPACT_TIMESTAMP_WIDTH_CSS_VARIABLE).map(drop)
            } else {
                style.set_property(COMPACT_TIMESTAMP_WIDTH_CSS_VARIABLE, &next)
            };
            last_width.replace(next);
        }));
        update_width();
        let frame: Rc<Cell<Option<Frame>>> = Rc::default();
        let observer = ResizeWatch::new(&[&timestamp], with!((frame) move |_| {
            let update_width = update_width.clone();
            frame.set(Some(Frame::next(move |_| update_width())));
        }));
        Some(move || {
            drop(observer);
            frame.take();
            let _ = message.style().remove_property(COMPACT_TIMESTAMP_WIDTH_CSS_VARIABLE);
        })
    });
    timestamp
}

/// The time at the left, then everything else on one line with the name.
#[component]
pub fn CompactMessageLayout(message: Rc<Message>, should_group: bool, children: Node) -> Node {
    let timestamp = use_measured_compact_timestamp_width();
    let class_name = if should_group { styles::messageTimestampCompactHover } else { styles::messageTimestampCompact };
    jsx! {
        <div className={styles::compactContentWrapper} data-flx="channel.compact-message-layout.compact-content">
            <TimestampWithTooltip date={message.timestamp} className={class_name} containerRef={timestamp}>
                <span className={styles::copyOnly} data-flx="channel.compact-message-layout.compact-timestamp.copy-only">"["</span>
                {get_formatted_time(message.timestamp)}
                <span className={styles::copyOnly} data-flx="channel.compact-message-layout.compact-timestamp.copy-only--2">"]"</span>
            </TimestampWithTooltip>
            <div className={styles::compactBody} data-flx="channel.compact-message-layout.compact-body">{children}</div>
        </div>
    }
}

#[component]
pub fn CompactAuthorPrefix(
    message: Rc<Message>,
    author: Rc<User>,
    guild_id: Option<Id>,
    member: Option<Rc<GuildMember>>,
    show_avatar: bool,
    show_timeout_indicator: bool,
    is_hovering: bool,
    preview_overrides: Option<MessagePreviewOverrides>,
) -> Node {
    let overrides = preview_overrides.unwrap_or_default();
    let icon_role = overrides.icon_role.unwrap_or_else(|| member.as_ref().and_then(|member| member.icon_role()));
    let copy = message.is_crosspost_copy();
    let id = author.id;
    jsx! {
        <span className={styles::compactAuthorPrefix} data-flx="channel.compact-message-layout.compact-author-prefix.compact-author-prefix"
            data-compact-message-prefix="true">
            <span className={styles::copyOnly} data-flx="channel.compact-message-layout.compact-author-prefix.copy-only">" "</span>
            {(author.bot || copy).then(|| jsx! {
                <UserTag className={styles::userTagCompact} system={author.system} variant={copy.then_some(UserTagVariant::Community)}
                    data-flx="channel.compact-message-layout.compact-author-prefix.user-tag-compact" />
            })}
            {is_original_poster(message.channel_id, id).then(|| jsx! {
                <UserTag className={styles::userTagCompact} variant={UserTagVariant::Op}
                    data-flx="channel.compact-message-layout.compact-author-prefix.user-tag-compact--op" />
            })}
            {show_avatar.then(|| jsx! {
                <MessageAvatar user={&author} message={&message} guildId={guild_id} size={16} className={styles::messageAvatarCompact}
                    isHovering={is_hovering} />
            })}
            <span className={styles::messageAuthorPart} data-flx="channel.compact-message-layout.compact-author-prefix.message-author-part">
                {show_timeout_indicator.then(|| jsx!(<MessageTimeoutIndicator guildId={message.guild_id} userId={id} />))}
                <span className={styles::messageAuthorName}
                    data-flx="channel.compact-message-layout.compact-author-prefix.message-author-name">
                    <MessageUsername user={&author} message={&message} guildId={guild_id} member={member}
                        className={styles::messageUsername} previewColor={overrides.username_color}
                        previewName={overrides.display_name} />
                    {icon_role.map(|role| jsx!(<RoleIcon role={role} size={16} className={styles::messageRoleIcon} />))}
                </span>
            </span>
            <span className={styles::copyOnly} data-flx="channel.compact-message-layout.compact-author-prefix.copy-only--2">":"" "</span>
        </span>
    }
}
