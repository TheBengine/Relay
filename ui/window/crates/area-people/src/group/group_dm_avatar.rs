// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/GroupDMAvatar.tsx

use super::group_dm_color_utils::get_group_dm_accent_color;
use base::constants::status_constants::status_types::{DND, IDLE, INVISIBLE, OFFLINE, ONLINE};
use base::{tr, Id};
use css::BaseAvatar as base_avatar_styles;
use css::GroupDMAvatar as styles;
use icons::UsersIcon;
use state::user::avatar_utils;
use state::{presence, transient_presence, users, Channel};
use std::rc::Rc;
use ui::components::avatar_status_layout::{avatar_status_layout, AvatarStatusLayout};
use ui::constants::typing_constants::{TYPING_BRIDGE_RIGHT_SHIFT_RATIO, TYPING_DOT_GAP_RATIO, TYPING_DOT_SIZE_RATIO};
use ui::theme::rem_from_px;
use ui::utils::status_types::{normalize_status, status_type_label};
use ui::Tooltip;
use view::prelude::*;

const GROUP_STATUS_PRIORITY: [&str; 3] = [ONLINE, IDLE, DND];

fn is_offline_status(status: &str) -> bool {
    status == OFFLINE || status == INVISIBLE
}

fn get_status_priority(status: &str) -> usize {
    GROUP_STATUS_PRIORITY.iter().position(|known| *known == status).unwrap_or(GROUP_STATUS_PRIORITY.len())
}

fn compute_group_status(channel: &Channel) -> Option<Str> {
    let mut found: Option<Str> = None;
    for id in channel.recipient_ids.iter() {
        let own = presence().get_status(*id);
        let status = if is_offline_status(&own) { transient_presence().get_status(*id) } else { own };
        if is_offline_status(&status) {
            continue;
        }
        if found.as_ref().is_none_or(|found| get_status_priority(&status) < get_status_priority(found)) {
            found = Some(status);
        }
    }
    found
}

fn render_group_status_dot(status: &str, size: f64, is_typing: bool) -> Node {
    let layout = avatar_status_layout(size, false);
    if !layout.supports_status {
        return Node::Empty;
    }
    let status = normalize_status(status);
    let color = Str::from(format!("var(--status-{status})"));
    let label = status_type_label(status);
    let (width, height, right, bottom) = if is_typing {
        (layout.inner_typing_width, layout.inner_typing_height, layout.inner_typing_right, layout.inner_typing_bottom)
    } else {
        (layout.inner_status_width, layout.inner_status_height, layout.inner_status_right, layout.inner_status_bottom)
    };
    let said = if is_typing {
        tr!("Typing indicator, status: {effectiveStatusLabel}", effectiveStatusLabel = label.clone())
    } else {
        tr!("{effectiveStatusLabel} status", effectiveStatusLabel = label.clone())
    };
    let least = layout.inner_typing_width.min(layout.inner_typing_height);
    let rounded = |value: f64| rem_from_px((value + 0.5).floor());
    let content = if is_typing {
        jsx! {
            <div
                style={style! {
                    "width" => "100%", "height" => "100%", "background-color" => color, "border-radius" => "inherit",
                    "display" => "flex", "align-items" => "center", "justify-content" => "center", "overflow" => "hidden",
                }}
                data-flx="app.group-dm-avatar.render-group-status-dot.div">
                <div className={base_avatar_styles::typingDots} style={style! { "gap" => rounded(least * TYPING_DOT_GAP_RATIO) }}
                    data-flx="app.group-dm-avatar.render-group-status-dot.div--2">
                    {["0s", "0.25s", "0.5s"].iter().map(|delay| jsx! {
                        <div
                            key={*delay}
                            className={base_avatar_styles::typingDot}
                            style={style! {
                                "width" => rounded(least * TYPING_DOT_SIZE_RATIO),
                                "height" => rounded(least * TYPING_DOT_SIZE_RATIO),
                                "background-color" => "white", "border-radius" => "50%", "animation-delay" => *delay,
                            }}
                            data-flx="app.group-dm-avatar.render-group-status-dot.div--3"
                        />
                    }).collect::<Vec<_>>()}
                </div>
            </div>
        }
    } else {
        jsx! {
            <svg width={rem_from_px(layout.inner_status_width)} height={rem_from_px(layout.inner_status_height)}
                viewBox="0 0 1 1" aria-hidden={true} data-flx="app.group-dm-avatar.render-group-status-dot.svg">
                <rect x={0} y={0} width={1} height={1} fill={color} mask={format!("url(#flx-mask-presence-{status})")}
                    data-flx="app.group-dm-avatar.render-group-status-dot.rect" />
            </svg>
        }
    };
    jsx! {
        <Tooltip text={label} data-flx="app.group-dm-avatar.render-group-status-dot.tooltip">
            <div
                className={styles::statusDot}
                style={style! {
                    "right" => rem_from_px(right), "bottom" => rem_from_px(bottom),
                    "width" => rem_from_px(width), "height" => rem_from_px(height),
                    "border-radius" => rem_from_px(height / 2.0),
                    "display" => "flex", "align-items" => "center", "justify-content" => "center",
                }}
                role="img"
                aria-label={said}
                data-flx="app.group-dm-avatar.render-group-status-dot.status-dot">
                {content}
            </div>
        </Tooltip>
    }
}

fn render_typing_cutouts(layout: &AvatarStatusLayout) -> Vec<Node> {
    let extend = (layout.inner_typing_width - layout.inner_status_width).max(0.0);
    let (cx, cy, r) = (layout.cutout_cx, layout.cutout_cy, layout.cutout_radius);
    let shift = extend * TYPING_BRIDGE_RIGHT_SHIFT_RATIO;
    let bridge = cx - extend + shift;
    if r <= 0.0 {
        return Vec::new();
    }
    if extend <= 0.0 {
        return vec![jsx! {
            <circle key="status-cutout" cx={cx} cy={cy} r={r} fill="black" data-flx="app.group-dm-avatar.render-typing-cutouts.circle" />
        }];
    }
    vec![
        jsx! {
            <circle key="typing-right-cap" cx={cx + shift} cy={cy} r={r} fill="black"
                data-flx="app.group-dm-avatar.render-typing-cutouts.circle--2" />
        },
        jsx! {
            <rect key="typing-bridge" x={bridge} y={cy - r} width={extend} height={r * 2.0} fill="black"
                data-flx="app.group-dm-avatar.render-typing-cutouts.rect" />
        },
        jsx! {
            <circle key="typing-left-cap" cx={bridge} cy={cy} r={r} fill="black"
                data-flx="app.group-dm-avatar.render-typing-cutouts.circle--3" />
        },
    ]
}

/// `(top, left, size)`.
fn get_avatar_position(count: usize, index: usize, size: f64) -> (f64, f64, f64) {
    match count {
        2 => {
            let avatar = size * 0.7;
            let inset = (size * 0.06).min(avatar * 0.18);
            if index == 0 { (inset, 0.0, avatar) } else { (size - avatar - inset, size - avatar, avatar) }
        }
        3 => {
            let avatar = size * 0.68;
            let inset = (size * 0.04).min(avatar * 0.12);
            match index {
                0 => (inset, 0.0, avatar),
                1 => (inset, size - avatar, avatar),
                _ => (size - avatar - inset, (size - avatar) / 2.0, avatar),
            }
        }
        _ => (0.0, 0.0, size),
    }
}

/// `status_override`: in place of the best status among the members.
#[component]
pub fn GroupDMAvatar(
    channel: Rc<Channel>,
    size: u32,
    is_typing: bool,
    disable_status_indicator: bool,
    status_override: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let size = f64::from(size);
    let current_user = users().current_user();
    let icon_url = avatar_utils::get_channel_icon_url(channel.id, channel.icon.as_deref(), None, false);
    let status = (!disable_status_indicator)
        .then(|| status_override.or_else(|| compute_group_status(&channel)))
        .flatten()
        .filter(|status| !is_offline_status(status));
    let shows_dot = status.is_some();
    let shows_typing = is_typing && shows_dot;
    let mask_id = use_id();
    let dot = |size: f64| status.as_ref().map(|status| render_group_status_dot(status, size, shows_typing));

    if !icon_url.is_empty() {
        let layout = avatar_status_layout(size, false);
        let half = size / 2.0;
        let cutout = if !(layout.supports_status && shows_dot) {
            Node::Empty
        } else if shows_typing {
            jsx! { <>{render_typing_cutouts(&layout)}</> }
        } else {
            jsx! {
                <circle cx={layout.cutout_cx} cy={layout.cutout_cy} r={layout.cutout_radius} fill="black"
                    data-flx="app.group-dm-avatar.circle--2" />
            }
        };
        return jsx! {
            <div className={styles::container} style={style! { "width" => rem_from_px(size), "height" => rem_from_px(size) }}
                data-flx="app.group-dm-avatar.container" {..rest}>
                <svg viewBox={format!("0 0 {size} {size}")} className={styles::iconImageContainer} aria-hidden={true}
                    role="presentation" data-flx="app.group-dm-avatar.icon-image-container">
                    <defs data-flx="app.group-dm-avatar.defs">
                        <mask id={mask_id.clone()} maskUnits="userSpaceOnUse" x={0} y={0} width={size} height={size}
                            data-flx="app.group-dm-avatar.mask">
                            <circle cx={half} cy={half} r={half} fill="white" data-flx="app.group-dm-avatar.circle" />
                            {cutout}
                        </mask>
                    </defs>
                    <image href={icon_url} width={size} height={size} mask={format!("url(#{mask_id})")}
                        preserveAspectRatio="xMidYMid slice" data-flx="app.group-dm-avatar.image" />
                </svg>
                {dot(size)}
            </div>
        };
    }

    let Some(first) = channel.recipient_ids.first().copied() else {
        let color = get_group_dm_accent_color(&channel.id.to_string());
        return jsx! {
            <div className={styles::defaultIconContainer}
                style={style! { "width" => rem_from_px(size), "height" => rem_from_px(size), "background-color" => color }}
                data-flx="app.group-dm-avatar.default-icon-container" {..rest}>
                <UsersIcon weight="fill" className={styles::defaultIcon}
                    style={style! { "width" => rem_from_px(size * 0.5), "height" => rem_from_px(size * 0.5) }}
                    data-flx="app.group-dm-avatar.default-icon" />
                {dot(size)}
            </div>
        };
    };

    let shown: Vec<Id> = match current_user {
        Some(me) if channel.recipient_ids.len() == 1 => vec![first, me.id],
        _ => channel.recipient_ids.iter().copied().take(3).collect(),
    };
    let count = shown.len();
    let cluster = if count == 3 { size.min(32.0) } else { size };
    let layout = avatar_status_layout(cluster, false);
    let border = 2.0;
    let masks = shown.iter().enumerate().map(|(index, user_id)| {
        let (top, left, avatar) = get_avatar_position(count, index, cluster);
        let radius = avatar / 2.0;
        let mut cutouts: Vec<Node> = (index + 1..count)
            .map(|other| {
                let (top, left, avatar) = get_avatar_position(count, other, cluster);
                jsx! {
                    <circle key={format!("cutout-{other}")} cx={left + avatar / 2.0} cy={top + avatar / 2.0} r={avatar / 2.0 + border}
                        fill="black" data-flx="app.group-dm-avatar.circle--3" />
                }
            })
            .collect();
        let is_bottom_right = (count == 2 && index == 1) || (count == 3 && index == 2);
        if shows_dot && is_bottom_right && layout.supports_status {
            if shows_typing {
                cutouts.extend(render_typing_cutouts(&layout));
            } else if layout.cutout_radius > 0.0 {
                cutouts.push(jsx! {
                    <circle key="status-cutout" cx={layout.cutout_cx} cy={layout.cutout_cy} r={layout.cutout_radius} fill="black"
                        data-flx="app.group-dm-avatar.circle--4" />
                });
            }
        }
        jsx! {
            <mask key={user_id.to_string()} id={format!("{mask_id}-avatar-{index}")} maskUnits="userSpaceOnUse" x={0} y={0}
                width={cluster} height={cluster} data-flx="app.group-dm-avatar.mask--2">
                <circle cx={left + radius} cy={top + radius} r={radius} fill="white" data-flx="app.group-dm-avatar.circle--5" />
                {cutouts}
            </mask>
        }
    });
    let masks = masks.collect::<Vec<_>>();
    let images = shown.iter().enumerate().map(|(index, user_id)| {
        let (top, left, avatar) = get_avatar_position(count, index, cluster);
        let radius = avatar / 2.0;
        let url = match users().get_user(*user_id) {
            Some(user) => avatar_utils::get_user_avatar_url(user.id, user.avatar.as_deref(), false, None),
            None => avatar_utils::get_default_avatar_url(*user_id),
        };
        jsx! {
            <image key={user_id.to_string()} href={url} x={left} y={top} width={avatar} height={avatar}
                mask={format!("url(#{mask_id}-avatar-{index})")} preserveAspectRatio="xMidYMid slice"
                clipPath={format!("circle({radius}px at {radius}px {radius}px)")} data-flx="app.group-dm-avatar.image--2" />
        }
    });
    let images = images.collect::<Vec<_>>();
    jsx! {
        <div className={styles::multiAvatarContainer} style={style! { "width" => rem_from_px(cluster), "height" => rem_from_px(cluster) }}
            data-flx="app.group-dm-avatar.multi-avatar-container" {..rest}>
            <svg viewBox={format!("0 0 {cluster} {cluster}")}
                style={style! { "position" => "absolute", "inset" => 0, "overflow" => "visible" }}
                aria-hidden={true} role="presentation" data-flx="app.group-dm-avatar.presentation">
                <defs data-flx="app.group-dm-avatar.defs--2">{masks}</defs>
                {images}
            </svg>
            {dot(cluster)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_those_of_the_saved_window() {
        assert_eq!(get_avatar_position(2, 0, 32.0), (1.92, 0.0, 22.4));
        assert_eq!(get_avatar_position(2, 1, 32.0), (7.6800000000000015, 9.600000000000001, 22.4));
        assert_eq!(get_avatar_position(1, 0, 40.0), (0.0, 0.0, 40.0));
    }
}
