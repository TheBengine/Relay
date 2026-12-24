// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildLayout.tsx. Left out: phones, visits and communities for staff only, which Relay does not have

use super::guild_nagbars::{dismissed_nagbars, GuildMfaRequirementNagbar, InvitesDisabledNagbar};
use super::guild_navbar::GuildNavbar;
use super::guild_sidebar_skeleton::GuildSidebarSkeleton;
use crate::from_slots;
use crate::invite::invite_utils::can_invite_to_channel;
use base::constants::channel_constants::GUILD_TEXT_BASED_CHANNEL_TYPES;
use base::constants::guild_constants::{guild_features, guild_mfa_level};
use base::{tr, Id, Permissions};
use css::GuildLayout as styles;
use icons::{Icon, IconRef, NetworkSlashIcon, SmileySadIcon};
use shared::top_nagbar_context::TOP_NAGBAR_CONTEXT;
use state::navigation::navigation::NavigationMode;
use state::navigation::routes;
use state::permissions::permission::On;
use state::permissions::permission_utils::compute_permissions;
use state::slots;
use state::{
    channels, component_bus, guild_availability, guild_mature_content_agree, guilds, navigation, permission, selected_channel, users,
    Guild,
};
use view::prelude::*;

const MAX_VISIBLE_NAGBARS: usize = 2;

#[component]
fn GuildUnavailable(icon: IconRef, title: Str, description: Str, action: Node) -> Node {
    jsx! {
        <div className={styles::guildUnavailableContainer} data-flx="app.guild-layout.guild-unavailable.guild-unavailable-container">
            <div className={styles::guildUnavailableContent} data-flx="app.guild-layout.guild-unavailable.guild-unavailable-content">
                <Icon icon={icon} className={styles::guildUnavailableIcon}
                    data-flx="app.guild-layout.guild-unavailable.guild-unavailable-icon" />
                <h1 className={styles::guildUnavailableTitle} data-flx="app.guild-layout.guild-unavailable.guild-unavailable-title">
                    {title}
                </h1>
                <p className={styles::guildUnavailableDescription}
                    data-flx="app.guild-layout.guild-unavailable.guild-unavailable-description">{description}</p>
                {action}
            </div>
        </div>
    }
}

fn has_mfa_gated_permissions(guild: &Guild) -> bool {
    let Some(me) = users().current_user() else { return false };
    compute_permissions(me.id, guild, None, None, false).has_any(Permissions::ELEVATED)
}

fn shows_mfa_requirement(guild: &Guild) -> bool {
    let without_second_factor = users().current_user().is_none_or(|me| !me.mfa_enabled.or(false));
    without_second_factor
        && guild.mfa_level == guild_mfa_level::ELEVATED
        && has_mfa_gated_permissions(guild)
        && !dismissed_nagbars().mfa_requirement(guild.id)
}

fn shows_invites_disabled(guild: &Guild, selected: Id) -> bool {
    let Some(guild_id) = channels().get_channel(selected).and_then(|channel| channel.guild_id) else { return false };
    guild.has_feature(guild_features::INVITES_DISABLED)
        && !dismissed_nagbars().invites_disabled(guild.id)
        && (can_invite_to_channel(Some(selected), Some(guild_id))
            || permission().can(Permissions::MANAGE_GUILD, On::either(None, Some(guild_id))))
}

/// `data-flx` of the frame, its content and the main part; the source numbers them by case.
type Names = (&'static str, &'static str, &'static str);

fn frame(names: Names, nagbars: Option<Node>, sidebar: Node, main: Node) -> Node {
    let container = if nagbars.is_some() { styles::guildLayoutContainerWithNagbar } else { styles::guildLayoutContainer };
    jsx! {
        <div className={container} data-flx={names.0}>
            {nagbars}
            <div className={styles::guildLayoutContent} data-flx={names.1}>
                {sidebar}
                <div className={styles::guildMainContent} data-flx={names.2}>{main}</div>
            </div>
        </div>
    }
}

/// Header and channel list of the community in the address, with the page beside them.
#[component]
pub fn GuildLayout(children: Node) -> Node {
    let params = router::use_params();
    let parse = |name: &str| params.get(name).and_then(|id| id.parse::<Id>().ok());
    let (guild_id, channel_id) = (parse("guildId"), parse("channelId"));
    let guild = guild_id.and_then(|id| guilds().get_guild(id));
    let unavailable = guild_id.is_some_and(|id| guild_availability().unavailable_guilds.contains(&id))
        || guild.as_ref().is_some_and(|guild| guild.unavailable);
    let known = guild_id.map(|id| channels().get_guild_channels(id));
    let is_text_based = |kind: u32| GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&kind);
    let first_text = known.filter(|_| guild.is_some());
    let first_text = first_text.and_then(|all| all.iter().find(|channel| is_text_based(channel.kind)).map(|channel| channel.id));
    let is_live = users().current_user().is_some();

    let selected = selected_channel().current_channel_id();
    let current = guild.as_ref().zip(selected);
    let top_nagbars = use_context(&TOP_NAGBAR_CONTEXT);
    let room = MAX_VISIBLE_NAGBARS.saturating_sub(top_nagbars);
    let mfa_nagbar = room > 0 && current.is_some_and(|(guild, _)| shows_mfa_requirement(guild));
    let invites_nagbar =
        room > usize::from(mfa_nagbar) && current.is_some_and(|(guild, selected)| shows_invites_disabled(guild, selected));
    let own_nagbars = usize::from(mfa_nagbar) + usize::from(invites_nagbar);
    let nagbar_count = top_nagbars + own_nagbars;
    let previous_count = use_ref(|| nagbar_count);
    use_effect(nagbar_count, move || {
        if previous_count.replace(nagbar_count) != nagbar_count {
            component_bus::LAYOUT_RESIZED.dispatch(None);
        }
    });
    let has_guild = guild.is_some();
    let is_there = channel_id.is_some_and(|id| channels().get_channel(id).is_some());
    use_effect((is_live, has_guild, guild_id, channel_id, first_text, unavailable, is_there), move || {
        let (Some(guild_id), Some(channel_id), Some(first)) = (guild_id, channel_id, first_text) else { return };
        let gone = is_live && has_guild && !unavailable && !is_there;
        if gone && rx::untracked(|| navigation().pathname()) == routes::guild_channel(guild_id, Some(channel_id)) {
            navigation().navigate_to_guild(guild_id, Some(first), None, NavigationMode::Replace);
        }
    });
    let nagbars = guild_id.filter(|_| own_nagbars > 0).map(|guild_id| jsx! {
        <div className={styles::guildNagbarStack} data-flx="app.guild-layout.guild-nagbar-stack">
            {mfa_nagbar.then(|| jsx! { <GuildMfaRequirementNagbar guildId={guild_id} /> })}
            {invites_nagbar.then(|| jsx! { <InvitesDisabledNagbar guildId={guild_id} /> })}
        </div>
    });

    let page = match guild {
        _ if from_slots::call_fullscreen() => jsx! {
            <div className={styles::guildLayoutContainer} data-flx="app.guild-layout.guild-layout-container.fullscreen">
                <div className={cx![styles::guildLayoutContent, styles::guildLayoutContentFullscreen]}
                    data-flx="app.guild-layout.guild-layout-content.fullscreen">
                    <div key="guild-main-content" className={cx![styles::guildMainContent, styles::guildMainContentFullscreen]}
                        data-flx="app.guild-layout.guild-main-content.fullscreen">{children}</div>
                </div>
            </div>
        },
        None if !is_live && !unavailable => frame(
            (
                "app.guild-layout.guild-layout-container.pending",
                "app.guild-layout.guild-layout-content.pending",
                "app.guild-layout.guild-main-content.pending",
            ),
            None,
            jsx! { <GuildSidebarSkeleton /> },
            Node::Empty,
        ),
        _ if unavailable => frame(
            (
                "app.guild-layout.guild-layout-container--3",
                "app.guild-layout.guild-layout-content--2",
                "app.guild-layout.guild-main-content--4",
            ),
            nagbars,
            jsx! { <GuildSidebarSkeleton /> },
            jsx! {
                <GuildUnavailable icon={NetworkSlashIcon::ICON} title={tr!("Community temporarily unavailable")}
                    description={tr!("Something went wrong. We're working on it.")} />
            },
        ),
        None => frame(
            (
                "app.guild-layout.guild-layout-container--4",
                "app.guild-layout.guild-layout-content--3",
                "app.guild-layout.guild-main-content--5",
            ),
            nagbars,
            Node::Empty,
            jsx! {
                <GuildUnavailable icon={SmileySadIcon::ICON} title={tr!("This is not the community you're looking for.")}
                    description={tr!("The community you're looking for may have been deleted or you may not have access to it.")} />
            },
        ),
        Some(guild) if first_text.is_none() && channel_id.is_some_and(|id| channels().get_channel(id).is_none()) => {
            let notice = slots::RELAY_GUILD_NOTICE.is_filled().then(|| slots::RELAY_GUILD_NOTICE.call(guild.id)).flatten();
            let main = match notice {
                Some(notice) => jsx! {
                    <GuildUnavailable icon={SmileySadIcon::ICON} title={notice.title} description={notice.body}
                        action={notice.action.unwrap_or_default()} />
                },
                None => jsx! {
                    <GuildUnavailable icon={SmileySadIcon::ICON} title={tr!("No accessible channels")}
                        description={tr!("You don't have access to any channels in this community.")} />
                },
            };
            frame(
                (
                    "app.guild-layout.guild-layout-container--5",
                    "app.guild-layout.guild-layout-content--4",
                    "app.guild-layout.guild-main-content--6",
                ),
                nagbars,
                jsx! { <GuildNavbar guild={guild} /> },
                main,
            )
        }
        Some(guild) if guild_mature_content_agree().is_guild_closed_to_viewer(Some(guild.id)) => frame(
            (
                "app.guild-layout.guild-layout-container--6",
                "app.guild-layout.guild-layout-content--5",
                "app.guild-layout.guild-main-content--7",
            ),
            nagbars,
            jsx! { <GuildSidebarSkeleton /> },
            slots::MATURE_CONTENT_GATE.call(guild.id),
        ),
        Some(guild) => frame(
            (
                "app.guild-layout.guild-layout-container--7",
                "app.guild-layout.guild-layout-content--6",
                "app.guild-layout.guild-main-content--8",
            ),
            nagbars,
            jsx! { <GuildNavbar guild={guild} /> },
            children,
        ),
    };
    TOP_NAGBAR_CONTEXT.provide(nagbar_count, page)
}
