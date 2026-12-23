// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelSourcePreview.tsx

use base::constants::media_proxy_asset_sizes::MEDIA_PROXY_ICON_SIZE_DEFAULT;
use base::tr;
use css::ChannelSourcePreview as styles;
use host::session::session;
use icons::{CaretRightIcon, UserIcon, UsersIcon, Weight};
use shared::group_dm_color_utils::get_group_dm_accent_color;
use shared::guild_icon::GuildIcon;
use shared::mention_badge::MentionBadge;
use state::channel::channel_utils;
use state::user::avatar_utils::{get_channel_icon_url, get_user_avatar_url};
use state::{channels, guilds, slots, users, Channel};
use std::rc::Rc;
use ui::theme::rem_from_px;
use ui::FocusRing;
use view::prelude::*;

pub(crate) fn get_channel_display_name(channel: &Channel) -> Str {
    if channel.is_private() {
        return channel_utils::get_dm_display_name(channel);
    }
    let name = channel.name.as_deref().map(str::trim).filter(|name| !name.is_empty());
    name.map_or_else(|| channel_utils::get_name(channel), |name| Str::from(name.to_owned()))
}

fn get_group_dm_member_count(channel: &Channel) -> usize {
    let me = session().user_id().filter(|me| !channel.recipient_ids.contains(me));
    channel.recipient_ids.len() + usize::from(me.is_some())
}

fn channel_icon(channel: &Channel, class: &'static str, data_flx: &'static str) -> Node {
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: Some(channel.id),
        kind: channel.kind,
        class_name: class.into(),
        data_flx: data_flx.into(),
        size: None,
    })
}

fn avatar_image(url: &str, label: Str, size: f64) -> Node {
    let size = rem_from_px(size);
    jsx! {
        <div className={styles::avatar} role="img" aria-label={label}
            style={style! { "width" => size.clone(), "height" => size, "background-image" => format!("url({url})") }}
            data-flx="channel.channel-source-preview.render-avatar-image.avatar" />
    }
}

fn avatar_fallback(label: Str, size: f64, background: Option<&'static str>, content: Node) -> Node {
    let size = rem_from_px(size);
    jsx! {
        <div className={styles::avatar} role="img" aria-label={label}
            style={style! { "width" => size.clone(), "height" => size, "background-color" => background }}
            data-flx="channel.channel-source-preview.render-avatar-fallback.avatar">
            {content}
        </div>
    }
}

fn channel_avatar(channel: &Channel, size: f64) -> Node {
    if let Some(guild_id) = channel.guild_id {
        let Some(guild) = guilds().get_guild(guild_id) else {
            let icon =
                channel_icon(channel, styles::fallbackIcon, "channel.channel-source-preview.render-channel-avatar.fallback-icon");
            return avatar_fallback(tr!("Channel"), size, None, icon);
        };
        return jsx! {
            <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} sizePx={size} role="img"
                aria-label={guild.name.clone()} data-flx="channel.channel-source-preview.render-channel-avatar.guild-icon" />
        };
    }
    if channel.is_dm() {
        if let Some(recipient) = channel.recipient_id().and_then(|id| users().get_user(id)) {
            let url = get_user_avatar_url(recipient.id, recipient.avatar.as_deref(), false, None);
            return avatar_image(&url, recipient.tag(), size);
        }
        return avatar_fallback(tr!("Direct message"), size, None, jsx! {
            <UserIcon className={styles::fallbackIcon} weight={Weight::Bold}
                data-flx="channel.channel-source-preview.render-channel-avatar.fallback-icon--2" />
        });
    }
    if channel.is_group_dm() {
        let url = get_channel_icon_url(channel.id, channel.icon.as_deref(), Some(MEDIA_PROXY_ICON_SIZE_DEFAULT.into()), true);
        if !url.is_empty() {
            return avatar_image(&url, tr!("Group"), size);
        }
        let color = get_group_dm_accent_color(&channel.id.to_string());
        return avatar_fallback(tr!("Group"), size, Some(color), jsx! {
            <UsersIcon className={styles::fallbackIcon} weight={Weight::Bold}
                data-flx="channel.channel-source-preview.render-channel-avatar.fallback-icon--3" />
        });
    }
    let (label, data_flx) = if channel.is_personal_notes() {
        (tr!("Personal notes"), "channel.channel-source-preview.render-channel-avatar.fallback-icon--4")
    } else {
        (tr!("Channel"), "channel.channel-source-preview.render-channel-avatar.fallback-icon--5")
    };
    avatar_fallback(label, size, None, channel_icon(channel, styles::fallbackIcon, data_flx))
}

/// From where a message is: the picture, the channel's name, and the community with the category.
#[component]
pub fn ChannelSourcePreview(
    channel: Rc<Channel>,
    on_click: Option<Callback>,
    #[default(0)] mention_count: u32,
    #[default(32.0)] avatar_size: f64,
) -> Node {
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    let category = channel.parent_id.and_then(|id| channels().get_channel(id));
    let name = get_channel_display_name(&channel);
    let display_name = if channel.is_dm() { Str::from(format!("@{name}")) } else { name };
    let category_name = category.and_then(|category| category.name.clone()).filter(|name| !name.is_empty());
    let subtext = if channel.is_group_dm() {
        let count = get_group_dm_member_count(&channel);
        Some(Node::Text(tr!("{count, plural, one {# member} other {# members}}", count = count)))
    } else {
        guild.map(|guild| match category_name {
            Some(category) => jsx! {
                <span className={styles::subtextBreadcrumb} data-flx="channel.channel-source-preview.subtext-breadcrumb">
                    <span data-flx="channel.channel-source-preview.span">{guild.name.clone()}</span>
                    <CaretRightIcon className={styles::subtextChevron} weight={Weight::Bold}
                        data-flx="channel.channel-source-preview.subtext-chevron" />
                    <span data-flx="channel.channel-source-preview.span--2">{category}</span>
                </span>
            },
            None => Node::Text(guild.name.clone()),
        })
    };
    let tone = if channel.is_group_dm() { styles::subtextPrimary } else { styles::subtextMuted };
    let name_content = jsx! {
        <span className={styles::nameText} data-flx="channel.channel-source-preview.name-text">{display_name.clone()}</span>
    };
    let name_action = match on_click {
        Some(on_click) => jsx! {
            <FocusRing offset={-2} ringClassName={styles::focusRingTight}
                data-flx="channel.channel-source-preview.render-name-action.focus-ring--2">
                <button type="button" className={styles::nameButton} onClick={move || on_click.run()}
                    aria-label={tr!("Jump to {display_name}", display_name = display_name)}
                    data-flx="channel.channel-source-preview.render-name-action.name-button.click">
                    {name_content}
                </button>
            </FocusRing>
        },
        None => name_content,
    };
    jsx! {
        <div className={styles::container} data-flx="channel.channel-source-preview.container">
            {channel_avatar(&channel, avatar_size)}
            <div className={styles::textContainer} data-flx="channel.channel-source-preview.text-container">
                <div className={styles::nameRow} data-flx="channel.channel-source-preview.name-row">
                    {channel.guild_id.map(|_| {
                        channel_icon(&channel, styles::channelIcon, "channel.channel-source-preview.channel-icon")
                    })}
                    {name_action}
                    {(mention_count > 0).then(|| jsx! { <MentionBadge mentionCount={mention_count} size="small" /> })}
                </div>
                {subtext.map(|subtext| jsx! {
                    <div className={cx![styles::subtext, tone]} data-flx="channel.channel-source-preview.subtext">{subtext}</div>
                })}
            </div>
        </div>
    }
}
