// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/avatars/AvatarStack.tsx and AvatarStackGeometry.ts

use crate::avatar::Avatar;
use base::{tr, Id};
use css::AvatarStack as styles;
use state::slots::{UserPopout, USER_POPOUT};
use state::user::nickname_utils;
use state::User;
use std::collections::HashMap;
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const AVATAR_STACK_OVERLAP_RATIO: f64 = -0.35;
const AVATAR_STACK_OUTLINE_RATIO: f64 = 0.05;
const AVATAR_STACK_MIN_OUTLINE_PX: f64 = 1.0;
const AVATAR_STACK_MAX_OUTLINE_PX: f64 = 3.0;

#[derive(Clone, Debug, PartialEq)]
pub struct AvatarStackGeometry {
    pub size_rem: Str,
    pub overlap_rem: Str,
    pub outline_rem: Str,
    pub step_rem: Str,
}

/// `Math.round`: a half goes up, also below zero.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn resolve_avatar_stack_geometry(size_px: u32, overlap_px: Option<f64>) -> AvatarStackGeometry {
    let size = f64::from(size_px);
    let overlap = overlap_px.unwrap_or_else(|| round(AVATAR_STACK_OVERLAP_RATIO * size));
    let outline = round(size * AVATAR_STACK_OUTLINE_RATIO).clamp(AVATAR_STACK_MIN_OUTLINE_PX, AVATAR_STACK_MAX_OUTLINE_PX);
    AvatarStackGeometry {
        size_rem: rem_from_px(size),
        overlap_rem: rem_from_px(overlap),
        outline_rem: rem_from_px(outline),
        step_rem: rem_from_px(size + overlap),
    }
}

/// Avatars that lie over each other, with the number of those left out behind them.
#[component]
pub fn AvatarStack(
    users: Vec<Rc<User>>,
    #[default(28)] size: u32,
    #[default(3)] max_visible: usize,
    overlap: Option<f64>,
    class_name: Option<Str>,
    guild_id: Option<Id>,
    channel_id: Option<Id>,
    /// Draws a person (with size and place) in its own way; one it draws nothing for is left out.
    render_avatar: Option<Callback<(Rc<User>, u32, usize), Node>>,
    #[default(true)] enable_profile_modal: bool,
    #[default(true)] show_tooltips: bool,
    remaining_content: Option<Node>,
    on_user_context_menu: Option<Callback<(MouseEvent, Rc<User>, usize)>>,
) -> Node {
    let visible_count = users.len().min(max_visible);
    let remaining_count = users.len() - visible_count;
    let mut seen: HashMap<Id, u32> = HashMap::new();
    let entry = |(index, user): (usize, &Rc<User>)| {
        let display_name = nickname_utils::get_nickname(user, guild_id, channel_id);
        let avatar = match &render_avatar {
            Some(render) => render.call((user.clone(), size, index)),
            None => jsx! { <Avatar user={user.clone()} size={size} guildId={guild_id} data-flx="ui.avatars.avatar-stack.avatar" /> },
        };
        if avatar.is_empty() {
            return None;
        }
        let shown = if enable_profile_modal {
            let button = jsx! {
                <FocusRing offset={-2}>
                    <button type="button" className={styles::avatarButton}
                        aria-label={tr!("Open profile for {displayName}", displayName = display_name.clone())}
                        data-flx="ui.avatars.avatar-stack.avatar-button">
                        {avatar}
                    </button>
                </FocusRing>
            };
            let button = if show_tooltips { jsx! { <Tooltip text={display_name.clone()}>{button}</Tooltip> } } else { button };
            if USER_POPOUT.is_filled() {
                USER_POPOUT.call(UserPopout { user: user.id, guild: guild_id, position: "right-start", child: button })
            } else {
                button
            }
        } else {
            let content = jsx! { <div className={styles::avatarContent} data-flx="ui.avatars.avatar-stack.avatar-content">{avatar}</div> };
            if show_tooltips { jsx! { <Tooltip text={display_name.clone()}>{content}</Tooltip> } } else { content }
        };
        let shown = match on_user_context_menu.clone() {
            Some(open) => {
                let user = user.clone();
                jsx! {
                    <div className={styles::avatarContextMenuWrap} role="group" aria-label={display_name}
                        onContextMenu={move |event: MouseEvent| open.call((event, user.clone(), index))}
                        data-flx="ui.avatars.avatar-stack.wrap-with-context-menu.avatar-context-menu-wrap.user-context-menu">
                        {shown}
                    </div>
                }
            }
            None => shown,
        };
        let occurrence = seen.entry(user.id).and_modify(|times| *times += 1).or_insert(0);
        let key = if *occurrence == 0 { user.id.to_string() } else { format!("{}:{occurrence}", user.id) };
        let masked = index + 1 < visible_count || remaining_count > 0;
        Some(jsx! {
            <div key={key} className={cx![styles::avatar, masked.then_some(styles::withMask)]} data-flx="ui.avatars.avatar-stack.avatar--2">
                {shown}
            </div>
        })
    };
    let entries: Vec<Node> = users.iter().take(max_visible).enumerate().filter_map(entry).collect();
    let remaining = (remaining_count > 0).then(|| {
        remaining_content.unwrap_or_else(|| jsx! {
            <div className={styles::remainingCount} data-flx="ui.avatars.avatar-stack.remaining-count">"+"{remaining_count}</div>
        })
    });
    let geometry = resolve_avatar_stack_geometry(size, overlap);
    let sizes = style! {
        "--avatar-size" => geometry.size_rem,
        "--avatar-overlap" => geometry.overlap_rem,
        "--avatar-outline" => geometry.outline_rem,
    };
    jsx! {
        <div className={cx![styles::container, class_name]} style={sizes} data-flx="ui.avatars.avatar-stack.container">
            {entries}
            {remaining}
        </div>
    }
}
