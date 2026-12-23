// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/components/InviteListItem.tsx, InviteDateToggle.tsx and
// invite/hooks/useInviteCountdown.ts

use crate::said;
use base::constants::channel_constants::channel_types;
use base::{numbers, texts, tr, wire};
use css::{InviteDateToggle as toggle_styles, InviteListItem as styles};
use icons::{ClipboardIcon, Weight, XIcon};
use state::slots::{self, InviteListPart, CHANNEL_ICON};
use state::user::{avatar_utils, date_formatting, nickname_utils};
use state::{channels, runtime_config, streamer_mode, users};
use std::rc::Rc;
use ui::checkbox::{Checkbox, CheckboxSize};
use ui::commands::text_copy_commands;
use ui::utils::keyboard_utils::stop_propagation_on_enter_space;
use ui::utils::short_relative_time_labels::format_short_relative_time;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// What the slot `INVITE_LIST_PART` draws.
pub fn invite_list_part(part: InviteListPart) -> Node {
    match part {
        InviteListPart::DateToggle { show_created, on_toggle } => jsx! { <InviteDateToggle showCreated={show_created} onToggle={on_toggle} /> },
        InviteListPart::Header { show_channel, show_created } => jsx! { <InviteListHeader showChannel={show_channel} showCreated={show_created} /> },
        InviteListPart::Item { invite, show_channel, show_created, on_revoke } => jsx! {
            <InviteListItem invite={invite} showChannel={show_channel} showCreated={show_created} onRevoke={on_revoke} />
        },
    }
}

#[component]
fn InviteDateToggle(show_created: bool, on_toggle: Callback<bool>) -> Node {
    jsx! {
        <div className={toggle_styles::container} data-flx="invite.invite-date-toggle.container">
            <Checkbox checked={show_created} onChange={on_toggle} size={CheckboxSize::SMALL} data-flx="invite.invite-date-toggle.checkbox.change">
                <span className={toggle_styles::label} data-flx="invite.invite-date-toggle.label">
                    {said(tr!("Show creation date instead of expiration date"))}
                </span>
            </Checkbox>
        </div>
    }
}

#[component]
fn InviteListHeader(show_channel: bool, show_created: bool) -> Node {
    jsx! {
        <div className={if show_channel { styles::header } else { styles::headerWithoutChannel }} data-flx="invite.invite-list-item.invite-list-header.header">
            <div className={styles::headerColumn} data-flx="invite.invite-list-item.invite-list-header.header-column">{said(tr!("Inviter"))}</div>
            {show_channel.then(|| jsx! {
                <div className={styles::headerColumn} data-flx="invite.invite-list-item.invite-list-header.header-column--2">{said(tr!("Channel"))}</div>
            })}
            <div className={styles::headerColumn} data-flx="invite.invite-list-item.invite-list-header.header-column--3">{said(tr!("Code"))}</div>
            <div className={styles::headerColumn} data-flx="invite.invite-list-item.invite-list-header.header-column--4">{said(tr!("Uses"))}</div>
            <div className={styles::headerColumn} data-flx="invite.invite-list-item.invite-list-header.header-column--5">
                {if show_created { said(tr!("Created")) } else { texts::EXPIRES.into_node() }}
            </div>
        </div>
    }
}

/// "02:23:59:01"; `None` once the time is up.
fn countdown(remaining_ms: f64) -> Option<String> {
    if remaining_ms <= 0.0 {
        return None;
    }
    let seconds = (remaining_ms / 1000.0) as u64;
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60);
    let days = if days > 0 { format!("{days:02}:") } else { String::new() };
    Some(format!("{days}{hours:02}:{minutes:02}:{:02}", seconds % 60))
}

/// The time left and whether it is counted in digits.
fn use_invite_countdown(expires_at: Option<f64>) -> (Str, bool) {
    let tick = use_state(|| 0u32);
    use_effect(expires_at.map(f64::to_bits), move || {
        expires_at.map(|_| {
            let timer = Timer::every(1000, move || tick.update(|tick| *tick = tick.wrapping_add(1)));
            move || drop(timer)
        })
    });
    tick.get();
    match expires_at.map(|at| countdown(at - base::time::now())) {
        None => (texts::NEVER.into(), false),
        Some(None) => (tr!("Expired"), false),
        Some(Some(left)) => (left.into(), true),
    }
}

#[component]
fn InviteListItem(invite: Rc<wire::Invite>, show_channel: bool, show_created: bool, on_revoke: Callback<Str>) -> Node {
    let (left, is_monospace) = use_invite_countdown(invite.expires_at.value().map(|at| at.ms()));
    let hide_links = streamer_mode().should_hide_invite_links();
    let guild = invite.guild.value().map(|guild| guild.id);
    let inviter = invite.inviter.value().and_then(|user| users().get_user(user.id));
    let channel = guild.and(invite.channel.value()).filter(|_| show_channel).and_then(|channel| channels().get_channel(channel.id));
    let category = channel.as_ref().and_then(|channel| channel.parent_id).and_then(|id| channels().get_channel(id));
    let uses = |count: Option<&u32>| guild.and(count).copied().unwrap_or(0);
    let used = numbers::number(f64::from(uses(invite.uses.value())));
    let uses_text = match uses(invite.max_uses.value()) {
        0 => used,
        max => format!("{used} / {}", numbers::number(f64::from(max))),
    };
    let created = guild.and(invite.created_at.value()).map(|at| at.ms());
    let (date, date_tooltip, is_monospace) = if show_created {
        let short = created.map_or(String::new(), |at| format_short_relative_time(at, false));
        (short.into(), created.map(date_formatting::get_formatted_date_time_with_seconds), false)
    } else {
        (left, None, is_monospace)
    };
    let date_class = if is_monospace { styles::dateTextMonospace } else { styles::dateText };
    let code = invite.code.clone();
    let copy = with!((code) move |event: MouseEvent| {
        event.stop_propagation();
        if !hide_links {
            let link = format!("{}/{code}", rx::untracked(|| runtime_config().invite_endpoint()));
            view::spawn(async move {
                text_copy_commands::copy(&link, false).await;
            });
        }
    });
    let revoke = with!((code) move |event: MouseEvent| {
        event.stop_propagation();
        on_revoke.call(code.clone());
    });
    let inviter = match inviter {
        Some(user) => jsx! {
            <>
                <img src={avatar_utils::get_user_avatar_url(user.id, user.avatar.as_deref(), false, None)} alt="" className={styles::avatar} data-flx="invite.invite-list-item.avatar" />
                <span className={styles::username} data-flx="invite.invite-list-item.username">{nickname_utils::get_nickname(&user, guild, None)}</span>
            </>
        },
        None => jsx! { <span className={styles::usernameUnknown} data-flx="invite.invite-list-item.username-unknown">{texts::UNKNOWN}</span> },
    };
    let channel = channel.map(|channel| jsx! {
        <div className={styles::channel} data-flx="invite.invite-list-item.channel">
            <span className={styles::label} data-flx="invite.invite-list-item.label--2">{said(tr!("Channel:"))}</span>
            {CHANNEL_ICON.call(slots::ChannelIcon {
                channel: Some(channel.id),
                kind: channel.kind,
                class_name: styles::channelIcon.into(),
                data_flx: "invite.invite-list-item.channel-icon".into(),
                size: Some("1.25rem".into()),
            })}
            <div className={styles::channelInfo} data-flx="invite.invite-list-item.channel-info">
                <span className={styles::channelName} data-flx="invite.invite-list-item.channel-name">{channel.name.clone()}</span>
                {(channel.kind != channel_types::GUILD_CATEGORY).then(|| jsx! {
                    <span className={styles::categoryName} data-flx="invite.invite-list-item.category-name">
                        {category.map_or_else(|| tr!("No category").into_node(), |category| category.name.clone().into_node())}
                    </span>
                })}
            </div>
        </div>
    });
    let date = match date_tooltip {
        Some(tooltip) => jsx! {
            <Tooltip text={tooltip} data-flx="invite.invite-list-item.tooltip--2">
                <span className={date_class} data-flx="invite.invite-list-item.date-text">{date}</span>
            </Tooltip>
        },
        None => jsx! { <span className={date_class} data-flx="invite.invite-list-item.date-text--2">{date}</span> },
    };
    jsx! {
        <div className={if show_channel { styles::itemWithChannel } else { styles::itemWithoutChannel }} data-flx="invite.invite-list-item.div">
            <div className={styles::inviter} data-flx="invite.invite-list-item.inviter">
                <span className={styles::label} data-flx="invite.invite-list-item.label">{said(tr!("Inviter:"))}</span>
                {inviter}
            </div>
            {channel}
            <div className={styles::code} data-flx="invite.invite-list-item.code">
                <span className={styles::label} data-flx="invite.invite-list-item.label--3">{said(tr!("Code:"))}</span>
                <span className={styles::inviteCode} data-flx="invite.invite-list-item.invite-code">
                    {if hide_links { tr!("Invite hidden while sharing") } else { code }}
                </span>
                <Tooltip text={if hide_links { tr!("Copy paused while sharing") } else { tr!("Copy invite link") }} data-flx="invite.invite-list-item.tooltip">
                    <FocusRing offset={-2.0} data-flx="invite.invite-list-item.focus-ring">
                        <button type="button" onClick={copy} className={styles::copyButtonHidden} aria-label={tr!("Copy invite link")} disabled={hide_links}
                            onKeyDown={stop_propagation_on_enter_space} data-flx="invite.invite-list-item.copy-button-hidden">
                            <ClipboardIcon className={styles::copyIcon} data-flx="invite.invite-list-item.copy-icon" />
                        </button>
                    </FocusRing>
                </Tooltip>
            </div>
            <div className={styles::uses} data-flx="invite.invite-list-item.uses">
                <span className={styles::label} data-flx="invite.invite-list-item.label--4">{said(tr!("Uses:"))}</span>
                <span className={styles::usesText} data-flx="invite.invite-list-item.uses-text">{uses_text}</span>
            </div>
            <div className={styles::date} data-flx="invite.invite-list-item.date">
                <span className={styles::label} data-flx="invite.invite-list-item.label--5">
                    {said(if show_created { tr!("Created:") } else { tr!("Expires:") })}
                </span>
                {date}
            </div>
            <Tooltip text={tr!("Revoke invite")} data-flx="invite.invite-list-item.tooltip--3">
                <FocusRing offset={-2.0} data-flx="invite.invite-list-item.focus-ring--2">
                    <button type="button" onClick={revoke} className={styles::revokeButtonHidden} aria-label={tr!("Revoke invite")}
                        onKeyDown={stop_propagation_on_enter_space} data-flx="invite.invite-list-item.revoke-button-hidden.stop-propagation">
                        <XIcon className={styles::revokeIcon} weight={Weight::Bold} data-flx="invite.invite-list-item.revoke-icon" />
                    </button>
                </FocusRing>
            </Tooltip>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::countdown;

    #[test]
    fn counts_down_in_digits() {
        assert_eq!(countdown(0.0), None);
        assert_eq!(countdown(3_661_500.0).as_deref(), Some("01:01:01"));
        assert_eq!(countdown(2.0 * 86_400_000.0 + 1000.0).as_deref(), Some("02:00:00:01"));
    }
}
