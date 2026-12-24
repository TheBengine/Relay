// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/StatusAwareAvatar.tsx

use super::Avatar;
use base::constants::status_constants::status_types::OFFLINE;
use base::Id;
use state::User;
use std::rc::Rc;
use view::prelude::*;

fn status_with_transient_fallback(user: Id) -> Str {
    let status = state::presence().get_status(user);
    if status == OFFLINE { state::transient_presence().get_status(user) } else { status }
}

/// An [`Avatar`] with the status the stores know, if none is given.
/// The source's `ListStatusAwareAvatar` is this one with `animateStatusCutout`.
#[component]
pub fn StatusAwareAvatar(
    user: Option<Rc<User>>,
    size: u32,
    exact_size: Option<f64>,
    force_animate: bool,
    force_animate_ignoring_settings: bool,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    disable_presence: bool,
    disable_status_tooltip: bool,
    avatar_url: Option<Str>,
    hover_avatar_url: Option<Str>,
    guild_id: Option<Id>,
    media_size: Option<u32>,
    status: Option<Str>,
    is_mobile: Option<bool>,
    animate_status_cutout: bool,
) -> Node {
    let Some(user) = user else { return Node::Empty };
    let has_presence = !(disable_presence || user.system);
    let status = has_presence.then(|| status.unwrap_or_else(|| status_with_transient_fallback(user.id)));
    let is_mobile = has_presence && is_mobile.unwrap_or_else(|| state::presence().is_mobile(user.id));
    jsx! {
        <Avatar
            user={user}
            size={size}
            exactSize={exact_size}
            status={status}
            isMobileStatus={is_mobile}
            forceAnimate={force_animate}
            forceAnimateIgnoringSettings={force_animate_ignoring_settings}
            isTyping={is_typing}
            showOffline={show_offline}
            className={class_name}
            isClickable={is_clickable}
            disableStatusTooltip={disable_status_tooltip}
            avatarUrl={avatar_url}
            hoverAvatarUrl={hover_avatar_url}
            guildId={guild_id}
            mediaSize={media_size}
            animateStatusCutout={animate_status_cutout}
            data-flx="ui.status-aware-avatar.avatar"
        />
    }
}
