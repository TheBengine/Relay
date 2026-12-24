// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/UserCard.tsx

use crate::avatars::Avatar;
use base::Id;
use css::UserCard as styles;
use state::theme::accent_color_utils::get_user_accent_color;
use state::user::avatar_utils::get_user_banner_url;
use state::user::nickname_utils::{format_tag_for_streamer_mode, get_nickname};
use state::User;
use std::rc::Rc;
use view::prelude::*;

/// Who someone is in a community, with `children` at the end.
#[component]
pub fn UserCard(user: Rc<User>, guild_id: Id, children: Node) -> Node {
    let banner = user.banner.value().filter(|banner| !banner.is_empty());
    let banner = banner.map(|banner| format!("url({})", get_user_banner_url(user.id, Some(banner), false, None)));
    let style = style! {
        "background-color" => get_user_accent_color(&user, user.banner_color.cloned()),
        "background-image" => banner,
    };
    jsx! {
        <div className={styles::card} data-flx="user.user-card.card">
            <div className={styles::banner} style={style} data-flx="user.user-card.banner" />
            <div className={styles::body} data-flx="user.user-card.body">
                <Avatar user={user.clone()} size={52} guildId={guild_id} data-flx="user.user-card.avatar" />
                <div className={styles::text} data-flx="user.user-card.text">
                    <span className={styles::name} data-flx="user.user-card.name">{get_nickname(&user, Some(guild_id), None)}</span>
                    <span className={styles::tag} data-flx="user.user-card.tag">{format_tag_for_streamer_mode(&user.tag())}</span>
                    <span className={styles::userId} data-flx="user.user-card.user-id">{user.id.to_string()}</span>
                </div>
                {children}
            </div>
        </div>
    }
}
