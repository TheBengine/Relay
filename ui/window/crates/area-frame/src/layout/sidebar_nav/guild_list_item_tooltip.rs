// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListItemTooltip.tsx, without stages.

use shared::skeleton::{line, Emphasis};
use crate::stores::rail_items::{voice_channel_icon, AvatarStack, GuildBadge, GuildCounts, FLX};
use crate::hooks::use_sidebar_voice_summary::{SidebarVoiceRow, SidebarVoiceRowKey};
use base::constants::guild_constants::guild_features;
use base::{tr, Id};
use css::GuildsLayout as styles;
use icons::{BellSlashIcon, MonitorPlayIcon};
use state::Guild;
use std::rc::Rc;
use ui::keybind_hint::KeybindHint;
use ui::keybind_hint::keybind_utils::KeyCombo;
use view::prelude::*;

const ONLINE_COUNT_SKELETON_WIDTH: &str = "2.125rem";
const MEMBER_COUNT_SKELETON_WIDTH: &str = "2.5rem";
const COUNT_SKELETON_HEIGHT: &str = "0.6875rem";

fn voice_row(guild: Id, row: SidebarVoiceRow) -> Node {
    let icon = match row.key {
        SidebarVoiceRowKey::Screenshare => jsx! {
            <MonitorPlayIcon weight="bold" className={styles::guildVoiceIcon}
                data-flx="app.sidebar-nav.guild-list-item-tooltip.voice-row.guild-voice-icon--2" />
        },
        SidebarVoiceRowKey::Voice => {
            voice_channel_icon(styles::guildVoiceIcon, "app.sidebar-nav.guild-list-item-tooltip.voice-row.guild-voice-icon")
        }
    };
    jsx! {
        <flx-app-guild-list-item-voice-info
            key={row.key.as_str()}
            className={cx![FLX, styles::guildVoiceInfo]}
            data-flx="app.sidebar-nav.guild-list-item-tooltip.voice-row.guild-voice-info"
        >
            {icon}
            <AvatarStack
                users={row.users}
                size={28}
                maxVisible={3}
                className={styles::guildVoiceAvatarStack}
                guildId={guild}
                data-flx="app.sidebar-nav.guild-list-item-tooltip.voice-row.guild-voice-avatar-stack"
            />
        </flx-app-guild-list-item-voice-info>
    }
}

/// What a count looks like before it is known.
fn loading_count(width: &'static str, label: Str, part: &str) -> Node {
    let flx = |end: &str| format!("app.sidebar-nav.guild-list-item-tooltip.{part}.{end}");
    jsx! {
        <span className={styles::guildTooltipStatText} aria-hidden="true" data-flx={flx("guild-tooltip-stat-text")}>
            {line(width, COUNT_SKELETON_HEIGHT, Emphasis::Default, "")}
            <span data-flx={flx("span")}>{label}</span>
        </span>
    }
}
fn known_count(text: Str, part: &str) -> Node {
    let flx = format!("app.sidebar-nav.guild-list-item-tooltip.{part}.guild-tooltip-stat-text--2");
    jsx! { <span className={styles::guildTooltipStatText} data-flx={flx}>{text}</span> }
}

#[component]
pub fn GuildListItemTooltip(
    guild: Rc<Guild>,
    can_manage_guild: bool,
    is_muted: bool,
    muted_text: Option<Str>,
    guild_counts: Option<GuildCounts>,
    formatting_locale: Str,
    voice_rows: Vec<SidebarVoiceRow>,
    navigation_keybind: Option<KeyCombo>,
) -> Node {
    let format_number = |number: u32| base::time::local_number(number.into(), &formatting_locale, "{}");
    let (online_part, member_part) = ("render-online-count", "render-member-count");
    let (online_count, member_count) = match guild_counts {
        None => (
            loading_count(ONLINE_COUNT_SKELETON_WIDTH, tr!("online"), online_part),
            loading_count(MEMBER_COUNT_SKELETON_WIDTH, tr!("members"), member_part),
        ),
        Some(counts) => {
            let members = tr!(
                "{memberCount} {rawMemberCount, plural, one {member} other {members}}",
                memberCount = format_number(counts.member_count),
                rawMemberCount = counts.member_count
            );
            let online = tr!("{onlineCount} online", onlineCount = format_number(counts.online_count));
            (known_count(online, online_part), known_count(members, member_part))
        }
    };
    let invites_paused_message = (can_manage_guild && guild.has_feature(guild_features::INVITES_DISABLED)).then(|| {
        if guild.has_feature(guild_features::RAID_DETECTED) {
            tr!("Invites are paused after a suspected raid")
        } else {
            tr!("Invites are currently paused in this community")
        }
    });
    let guild_id = guild.id;
    jsx! {
        <flx-app-guild-list-item-tooltip
            className={cx![FLX, styles::guildTooltipContainer, styles::guildTooltipFixedWidth]}
            data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-container"
        >
            <flx-app-guild-list-item-tooltip-header
                className={cx![FLX, styles::guildTooltipHeader]}
                data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-header"
            >
                <GuildBadge features={&guild.features} badgeIds={&guild.badge_ids} visibleCustomBadges={2} onLightSurface={true} />
                <span className={styles::guildTooltipName} data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-name">
                    {&guild.name}
                </span>
            </flx-app-guild-list-item-tooltip-header>
            {guild.unavailable.then(|| jsx! {
                <span className={styles::guildTooltipMessage} data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-message">
                    {tr!("Something went wrong. We're working on it.")}
                </span>
            })}
            {invites_paused_message.map(|message| jsx! {
                <span className={styles::guildTooltipMessage} data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-message--2">
                    {message}
                </span>
            })}
            {is_muted.then(|| jsx! {
                <flx-app-guild-list-item-muted-info
                    className={cx![FLX, styles::guildMutedInfo]}
                    data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-muted-info"
                >
                    <BellSlashIcon weight="fill" className={styles::guildMutedIcon}
                        data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-muted-icon" />
                    <span className={styles::guildMutedText} data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-muted-text">
                        {muted_text}
                    </span>
                </flx-app-guild-list-item-muted-info>
            })}
            <flx-app-guild-list-item-tooltip-stats
                className={cx![FLX, styles::guildTooltipStats]}
                aria-busy={if guild_counts.is_none() { "true" } else { "false" }}
                data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-stats"
            >
                <flx-app-guild-list-item-tooltip-stat
                    className={cx![FLX, styles::guildTooltipStat]}
                    data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-stat"
                >
                    <flx-app-guild-list-item-stat-dot
                        className={cx![FLX, styles::guildTooltipStatDot, styles::guildTooltipStatDotOnline]}
                        data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-stat-dot"
                    />
                    {online_count}
                </flx-app-guild-list-item-tooltip-stat>
                <flx-app-guild-list-item-tooltip-stat
                    className={cx![FLX, styles::guildTooltipStat]}
                    data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-stat--2"
                >
                    <flx-app-guild-list-item-stat-dot
                        className={cx![FLX, styles::guildTooltipStatDot, styles::guildTooltipStatDotMembers]}
                        data-flx="app.sidebar-nav.guild-list-item-tooltip.guild-tooltip-stat-dot--2"
                    />
                    {member_count}
                </flx-app-guild-list-item-tooltip-stat>
            </flx-app-guild-list-item-tooltip-stats>
            {voice_rows.into_iter().map(|row| voice_row(guild_id, row)).collect::<Vec<_>>()}
            {navigation_keybind.map(|combo| jsx! { <KeybindHint combo={combo} /> })}
        </flx-app-guild-list-item-tooltip>
    }
}
