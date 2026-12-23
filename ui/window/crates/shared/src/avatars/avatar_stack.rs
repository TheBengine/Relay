// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/avatars/AvatarStack.tsx

use super::avatar_stack_geometry::{
    resolve_avatar_stack_geometry, AVATAR_STACK_DEFAULT_MAX_VISIBLE, AVATAR_STACK_DEFAULT_SIZE_PX,
};
use super::Avatar;
use base::{tr, Id};
use css::AvatarStack as styles;
use state::slots::{self, UserPopout};
use state::user::nickname_utils::{get_nickname, NameScope};
use state::User;
use std::collections::HashMap;
use std::rc::Rc;
use ui::{FocusRing, Tooltip};
use view::prelude::*;

/// Which person, how large, and where in the stack.
pub type StackedAvatar = (Rc<User>, f64, usize);

/// Pictures one over the other: of `users`, or whatever stands in it.
#[component]
pub fn AvatarStack(
    children: Node,
    users: Option<Vec<Rc<User>>>,
    #[default(AVATAR_STACK_DEFAULT_SIZE_PX)] size: f64,
    #[default(AVATAR_STACK_DEFAULT_MAX_VISIBLE)] max_visible: usize,
    overlap: Option<f64>,
    class_name: Option<Str>,
    guild_id: Option<Id>,
    channel_id: Option<Id>,
    render_avatar: Option<Callback<StackedAvatar, Node>>,
    #[default(true)] enable_profile_modal: bool,
    #[default(true)] show_tooltips: bool,
    remaining_content: Node,
    on_user_context_menu: Option<Callback<(MouseEvent, Rc<User>, usize)>>,
) -> Node {
    let stand = |user: Rc<User>, index: usize| {
        let scope = guild_id.map_or(NameScope::NoGuild, NameScope::Guild);
        let display_name = get_nickname(&user, scope, channel_id);
        let avatar = render_avatar.as_ref().map(|render| render.call((user.clone(), size, index)));
        let avatar = avatar.filter(|node| !node.is_empty()).unwrap_or_else(|| jsx! {
            <Avatar user={&user} size={size} guildId={guild_id} data-flx="ui.avatars.avatar-stack.avatar" />
        });
        let tooltip = show_tooltips.then(|| display_name.clone());
        let node = if enable_profile_modal {
            let button = jsx! {
                <FocusRing offset={-2.0} data-flx="ui.avatars.avatar-stack.focus-ring">
                    <button type="button" className={styles::avatarButton}
                        aria-label={tr!("Open profile for {displayName}", displayName = &display_name)}
                        data-flx="ui.avatars.avatar-stack.avatar-button">
                        {avatar}
                    </button>
                </FocusRing>
            };
            if slots::USER_POPOUT.is_filled() {
                slots::USER_POPOUT.call(UserPopout {
                    channel: channel_id,
                    tooltip,
                    disable_context_menu: true,
                    ..UserPopout::new(user.id, guild_id, button)
                })
            } else {
                button
            }
        } else {
            let content = jsx! {
                <div className={styles::avatarContent} data-flx="ui.avatars.avatar-stack.avatar-content">{avatar}</div>
            };
            match tooltip {
                Some(text) => jsx! { <Tooltip text={text} data-flx="ui.avatars.avatar-stack.tooltip">{content}</Tooltip> },
                None => content,
            }
        };
        let Some(open_menu) = on_user_context_menu.clone() else { return node };
        jsx! {
            <div className={styles::avatarContextMenuWrap} role="group" aria-label={display_name}
                onContextMenu={with!((user) move |e: MouseEvent| open_menu.call((e, user.clone(), index)))}
                data-flx="ui.avatars.avatar-stack.wrap-with-context-menu.avatar-context-menu-wrap.user-context-menu">
                {node}
            </div>
        }
    };
    let entries: Vec<(Str, Node)> = match &users {
        Some(users) => {
            let mut seen = HashMap::new();
            let entry = |(index, user): (usize, &Rc<User>)| {
                let again = seen.entry(user.id).or_insert(0);
                *again += 1;
                let key = if *again == 1 { user.id.to_string() } else { format!("{}:{}", user.id, *again - 1) };
                (key.into(), stand(user.clone(), index))
            };
            users.iter().enumerate().map(entry).collect()
        }
        None => {
            let key = |(index, child): (usize, Node)| {
                (child.key().cloned().unwrap_or_else(|| format!("avatar-stack-child-{index}").into()), child)
            };
            children.to_vec().into_iter().enumerate().map(key).collect()
        }
    };
    let remaining_count = entries.len().saturating_sub(max_visible);
    let shown = entries.len() - remaining_count;
    let geometry = resolve_avatar_stack_geometry(size, overlap);
    let style = style! {
        "--avatar-size" => geometry.size_rem, "--avatar-overlap" => geometry.overlap_rem, "--avatar-outline" => geometry.outline_rem,
    };
    let places = entries.into_iter().take(max_visible).enumerate().map(|(index, (key, node))| jsx! {
        <div key={key} className={cx![styles::avatar, (index + 1 < shown || remaining_count > 0, styles::withMask)]}
            data-flx="ui.avatars.avatar-stack.avatar--2">
            {node}
        </div>
    });
    let remaining = if remaining_count == 0 {
        Node::Empty
    } else if remaining_content.is_empty() {
        jsx! {
            <div className={styles::remainingCount} data-flx="ui.avatars.avatar-stack.remaining-count">"+"{remaining_count}</div>
        }
    } else {
        remaining_content
    };
    jsx! {
        <div className={cx![styles::container, class_name]} style={style} data-flx="ui.avatars.avatar-stack.container">
            {places.collect::<Vec<_>>()}
            {remaining}
        </div>
    }
}
