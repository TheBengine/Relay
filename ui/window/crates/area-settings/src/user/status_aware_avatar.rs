// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/StatusAwareAvatar.tsx

// TODO: `Avatar` with its hover animation and custom status, when the controls have it; then this file goes.

use state::user::avatar_utils::get_user_avatar_url;
use state::User;
use std::rc::Rc;
use ui::components::BaseAvatar;
use view::prelude::*;

#[component]
pub fn StatusAwareAvatar(user: Rc<User>, size: f64, avatar_url: Option<Str>) -> Node {
    let status = state::presence().get_status(user.id);
    let label = format!("{} status", state::app::app_constants::get_status_type_label(&status));
    let url = avatar_url.unwrap_or_else(|| get_user_avatar_url(user.id, user.avatar.as_deref(), false, Some(128.0)));
    jsx! { <BaseAvatar size={size} avatarUrl={url} status={status} statusLabel={label} data-flx="ui.status-aware-avatar.avatar" /> }
}
