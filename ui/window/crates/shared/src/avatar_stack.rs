// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/avatars/{AvatarStack.tsx,AvatarStackGeometry.ts}

use crate::avatar::Avatar;
use base::{tr, Id};
use css::AvatarStack as styles;
use state::slots::{self, UserPopout};
use state::user::nickname_utils::{get_nickname, NameScope};
use state::User;
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

pub fn rem_from_px(px: f64) -> Str {
    format!("{}rem", px / 16.0).into()
}

struct Geometry {
    size: Str,
    overlap: Str,
    outline: Str,
}
fn resolve_avatar_stack_geometry(size: u32, overlap: Option<f64>) -> Geometry {
    let size = f64::from(size);
    // `Math.round`: halves go up, also below zero.
    let overlap = overlap.unwrap_or_else(|| (-0.35 * size + 0.5).floor());
    Geometry {
        size: rem_from_px(size),
        overlap: rem_from_px(overlap),
        outline: rem_from_px((size * 0.05).round().clamp(1.0, 3.0)),
    }
}

/// People side by side, each over the one before; a click opens the profile.
/// `render_avatar` draws a person in its own way; one it draws nothing for is left out.
#[component]
pub fn AvatarStack(
    users: Vec<Rc<User>>,
    #[default(28)] size: u32,
    #[default(3)] max_visible: usize,
    overlap: Option<f64>,
    class_name: Option<Str>,
    guild_id: Option<Id>,
    channel_id: Option<Id>,
    render_avatar: Option<Callback<(Rc<User>, u32), Node>>,
    #[default(true)] enable_profile_modal: bool,
    #[default(true)] show_tooltips: bool,
    remaining_content: Node,
    on_user_context_menu: Option<Callback<(MouseEvent, Rc<User>)>>,
    #[rest] rest: Attrs,
) -> Node {
    let _ = rest;
    let entry = |user: &Rc<User>| {
        let display_name = get_nickname(user, guild_id.map_or(NameScope::NoGuild, NameScope::Guild), channel_id);
        let avatar = match &render_avatar {
            Some(render) => render.call((user.clone(), size)),
            None => jsx! { <Avatar user={user.clone()} size={size} guildId={guild_id} data-flx="ui.avatars.avatar-stack.avatar" /> },
        };
        if avatar.is_empty() {
            return None;
        }
        let node = if enable_profile_modal {
            let button = jsx! {
                <FocusRing offset={-2} data-flx="ui.avatars.avatar-stack.focus-ring">
                    <button type="button" className={styles::avatarButton} aria-label={tr!("Open profile for {displayName}", displayName = &display_name)}
                        data-flx="ui.avatars.avatar-stack.avatar-button">
                        {avatar}
                    </button>
                </FocusRing>
            };
            let popout = if slots::USER_POPOUT.is_filled() {
                slots::USER_POPOUT.call(UserPopout { user: user.id, guild: guild_id, position: "right-start", child: button })
            } else {
                button
            };
            if show_tooltips { jsx! { <Tooltip text={&display_name}>{popout}</Tooltip> } } else { popout }
        } else {
            let content = jsx! {
                <div className={styles::avatarContent} data-flx="ui.avatars.avatar-stack.avatar-content">{avatar}</div>
            };
            if show_tooltips { jsx! { <Tooltip text={&display_name}>{content}</Tooltip> } } else { content }
        };
        let user = user.clone();
        Some(match on_user_context_menu.clone() {
            Some(open) => jsx! {
                <div className={styles::avatarContextMenuWrap} onContextMenu={with!((open, user) move |e: MouseEvent| open.call((e, user.clone())))}
                    role="group" aria-label={display_name}
                    data-flx="ui.avatars.avatar-stack.wrap-with-context-menu.avatar-context-menu-wrap.user-context-menu">
                    {node}
                </div>
            },
            None => node,
        })
    };
    let mut entries: Vec<(Str, Node)> = Vec::new();
    for (at, user) in users.iter().enumerate() {
        let occurrence = users.iter().take(at).filter(|other| other.id == user.id).count();
        let key = if occurrence == 0 { user.id.to_string() } else { format!("{}:{occurrence}", user.id) };
        if let Some(node) = entry(user) {
            entries.push((key.into(), node));
        }
    }
    let remaining = entries.len().saturating_sub(max_visible);
    entries.truncate(max_visible);
    let last = entries.len().saturating_sub(1);
    let geometry = resolve_avatar_stack_geometry(size, overlap);
    let place = style! {
        "--avatar-size" => geometry.size,
        "--avatar-overlap" => geometry.overlap,
        "--avatar-outline" => geometry.outline,
    };
    let shown = entries.into_iter().enumerate().map(|(at, (key, node))| jsx! {
        <div key={key} className={cx![styles::avatar, (at < last || remaining > 0).then_some(styles::withMask)]}
            data-flx="ui.avatars.avatar-stack.avatar--2">
            {node}
        </div>
    });
    let more = match (remaining, remaining_content.is_empty()) {
        (0, _) => Node::Empty,
        (_, false) => remaining_content,
        (more, true) => jsx! {
            <div className={styles::remainingCount} data-flx="ui.avatars.avatar-stack.remaining-count">{format!("+{more}")}</div>
        },
    };
    jsx! {
        <div className={cx![styles::container, class_name]} style={place} data-flx="ui.avatars.avatar-stack.container">
            {shown.collect::<Vec<_>>()}
            {more}
        </div>
    }
}
