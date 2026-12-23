// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/StatusAwareAvatar.tsx, and what it needs of Avatar.tsx

// TODO: use the one of `ui` when it has `Avatar` with pictures that move under the pointer; then this file goes.

use state::app::app_constants::get_status_type_label;
use state::user::avatar_utils::get_user_avatar_url;
use state::user::nickname_utils::{format_name_for_streamer_mode, format_tag_for_streamer_mode, get_nickname, NameScope};
use state::{presence, users, User};
use std::rc::Rc;
use ui::components::BaseAvatar;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

#[component]
pub fn StatusAwareAvatar(user: Rc<User>, size: f64, avatar_url: Option<Str>, class_name: Option<Str>, disable_presence: bool) -> Node {
    let status = (!disable_presence && !user.system).then(|| presence().get_status(user.id));
    let is_mobile = status.is_some() && presence().is_mobile(user.id);
    let label = status.as_deref().map(get_status_type_label);
    let url = avatar_url.unwrap_or_else(|| get_user_avatar_url(user.id, user.avatar.as_deref(), false, Some(size * app_rem_scale())));
    let is_self = users().current_user_id() == Some(user.id);
    jsx! {
        <BaseAvatar size={size} avatarUrl={url} status={status.clone()} isMobileStatus={is_mobile} showSkeleton className={class_name}
            userTag={format_tag_for_streamer_mode(&user.tag())} statusLabel={label}
            data-flx="ui.status-aware-avatar.avatar" data-flx-user-id={user.id.to_string()}
            data-flx-user-username={format_name_for_streamer_mode(&user.username)}
            data-flx-user-name={get_nickname(&user, NameScope::NoGuild, None)}
            data-flx-user-bot={user.bot.then_some("true")} data-flx-user-self={is_self.then_some("true")}
            data-flx-size={size.to_string()} data-flx-status={status} />
    }
}
