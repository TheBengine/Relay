// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/UserIdentityRow.tsx

use crate::avatars::Avatar;
use crate::controls::FLX;
use base::Id;
use css::UserIdentityRow as styles;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname};
use state::User;
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn UserIdentityRow(
    user: Rc<User>,
    guild_id: Option<Id>,
    channel_id: Option<Id>,
    #[default(40)] avatar_size: u32,
    class_name: Option<Str>,
) -> Node {
    jsx! { <>
        <Avatar user={user.clone()} size={avatar_size} guild_id={guild_id} class_name={class_name}
            data-flx="user.user-identity-row.avatar" />
        <flx-user-identity-row-info className={cx![FLX, styles::info]} data-flx="user.user-identity-row.info">
            <span className={styles::name} data-flx="user.user-identity-row.name">{get_nickname(&user, guild_id, channel_id)}</span>
            <span className={styles::tag} data-flx="user.user-identity-row.tag">{format_user_tag_for_streamer_mode(&user)}</span>
        </flx-user-identity-row-info>
    </> }
}
