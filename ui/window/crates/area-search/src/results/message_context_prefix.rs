// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/message_context_prefix/MessageContextPrefix.tsx

use css::MessageContextPrefix as styles;
use icons::{CaretRightIcon, Weight};
use shared::avatar::Avatar;
use shared::controls::group_dm_avatar_without_status;
use shared::guild_icon::GuildIcon;
use state::channel::channel_utils;
use state::{guilds, slots, users, Channel};
use std::rc::Rc;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn display_name(channel: &Channel) -> Str {
    if channel.is_private() {
        return channel_utils::get_dm_display_name(channel);
    }
    let name = channel.name.as_deref().unwrap_or_default().trim();
    if name.is_empty() { channel_utils::get_name(channel) } else { name.to_owned().into() }
}

fn plain_icon(channel: &Channel, class_name: &'static str, part: &'static str) -> Node {
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: Some(channel.id),
        kind: channel.kind,
        class_name: class_name.into(),
        data_flx: part.into(),
        size: None,
    })
}

fn channel_icon(channel: &Rc<Channel>) -> Node {
    if channel.is_dm() {
        let recipient = channel.recipient_ids.first().and_then(|id| users().get_user(*id));
        if let Some(user) = recipient {
            return jsx! {
                <div className={styles::channelIconAvatar}
                    data-flx="messaging.message-context-prefix.message-context-prefix.render-channel-icon.channel-icon-avatar">
                    <Avatar user={user} size={20} className={styles::channelIconAvatarImage}
                        data-flx="messaging.message-context-prefix.message-context-prefix.render-channel-icon.channel-icon-avatar-image" />
                </div>
            };
        }
    } else if channel.is_group_dm() {
        return jsx! {
            <div className={styles::channelIconAvatar}
                data-flx="messaging.message-context-prefix.message-context-prefix.render-channel-icon.channel-icon-avatar--2">
                {group_dm_avatar_without_status(channel, 20)}
            </div>
        };
    }
    let part = "messaging.message-context-prefix.message-context-prefix.render-channel-icon.channel-icon--2";
    plain_icon(channel, styles::channelIcon, part)
}

/// Above found messages: where they stand.
#[component]
pub fn MessageContextPrefix(channel: Rc<Channel>, show_guild_meta: bool, on_click: Callback) -> Node {
    let guild = channel.guild_id.filter(|_| show_guild_meta).and_then(|id| guilds().get_guild(id));
    let name = display_name(&channel);
    let label = match &guild {
        Some(guild) => jsx! {
            <span className={styles::channelScopeRow}
                data-flx="messaging.message-context-prefix.message-context-prefix.channel-scope-row">
                <GuildIcon id={guild.id} name={&guild.name} icon={guild.icon.clone()} className={styles::channelScopeGuildIcon}
                    sizePx={12.0} data-flx="messaging.message-context-prefix.message-context-prefix.channel-scope-guild-icon" />
                <span className={styles::channelScopeGuildName}
                    data-flx="messaging.message-context-prefix.message-context-prefix.channel-scope-guild-name">
                    {&guild.name}
                </span>
                <CaretRightIcon className={styles::channelScopeChevron} size={rem_from_px(12.0)} weight={Weight::Bold}
                    data-flx="messaging.message-context-prefix.message-context-prefix.channel-scope-chevron" />
                <span className={styles::channelScopeChannelInfo}
                    data-flx="messaging.message-context-prefix.message-context-prefix.channel-scope-channel-info">
                    {plain_icon(&channel, styles::channelScopeChannelIcon,
                        "messaging.message-context-prefix.message-context-prefix.channel-scope-channel-icon")}
                    <span className={styles::channelScopeChannelName}
                        data-flx="messaging.message-context-prefix.message-context-prefix.channel-scope-channel-name">
                        {name}
                    </span>
                </span>
            </span>
        },
        None => jsx! {
            <span className={styles::channelNameText}
                data-flx="messaging.message-context-prefix.message-context-prefix.channel-name-text">
                <span className={styles::channelNamePrimary}
                    data-flx="messaging.message-context-prefix.message-context-prefix.channel-name-primary">
                    {name}
                </span>
            </span>
        },
    };
    jsx! {
        <div className={styles::channelHeader} data-flx="messaging.message-context-prefix.message-context-prefix.div">
            {guild.is_none().then(|| channel_icon(&channel))}
            <FocusRing offset={Offset::all(-2.0)} ringClassName={styles::focusRingTight}>
                <button type="button" className={styles::channelNameButton} onClick={move || on_click.run()}
                    data-flx="messaging.message-context-prefix.message-context-prefix.channel-name-button.click">
                    {label}
                </button>
            </FocusRing>
        </div>
    }
}
