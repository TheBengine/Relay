// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/StatusAwareAvatar.tsx

use super::avatar::Avatar;
use crate::{presence, transient_presence, User};
use base::constants::status_constants::status_types::OFFLINE;
use base::Id;
use std::rc::Rc;
use view::prelude::*;

fn get_status_with_transient_fallback(user: Id) -> Str {
    let status = presence().get_status(user);
    if &*status != OFFLINE {
        return status;
    }
    transient_presence().get_status(user)
}

/// A person's picture with their status, which it finds out unless `status` says it. More attributes go to [`Avatar`].
#[component]
pub fn StatusAwareAvatar(
    user: Option<Rc<User>>,
    size: f64,
    disable_presence: bool,
    status: Option<Str>,
    is_mobile: Option<bool>,
    force_animate: bool,
    force_animate_ignoring_settings: bool,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    disable_status_tooltip: bool,
    /// `Some("")`: no picture of their own.
    avatar_url: Option<Str>,
    hover_avatar_url: Option<Str>,
    guild_id: Option<Id>,
    media_size: Option<f64>,
    animate_status_cutout: bool,
) -> Node {
    let Some(user) = user else { return Node::Empty };
    let without_presence = disable_presence || user.system;
    let status = (!without_presence).then(|| status.unwrap_or_else(|| get_status_with_transient_fallback(user.id)));
    let is_mobile = !without_presence && is_mobile.unwrap_or_else(|| presence().is_mobile(user.id));
    jsx! {
        <Avatar user={user} size={size} status={status} isMobileStatus={is_mobile} forceAnimate={force_animate}
            forceAnimateIgnoringSettings={force_animate_ignoring_settings} isTyping={is_typing} showOffline={show_offline}
            className={class_name} isClickable={is_clickable} disableStatusTooltip={disable_status_tooltip}
            avatarUrl={avatar_url} hoverAvatarUrl={hover_avatar_url} guildId={guild_id} mediaSize={media_size}
            animateStatusCutout={animate_status_cutout} data-flx="ui.status-aware-avatar.avatar" />
    }
}

/// For lists, where the space for the status opens and closes softly.
#[component]
pub fn ListStatusAwareAvatar(
    user: Option<Rc<User>>,
    size: f64,
    disable_presence: bool,
    status: Option<Str>,
    is_mobile: Option<bool>,
    force_animate: bool,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    disable_status_tooltip: bool,
    avatar_url: Option<Str>,
    hover_avatar_url: Option<Str>,
    guild_id: Option<Id>,
    media_size: Option<f64>,
) -> Node {
    jsx! {
        <StatusAwareAvatar user={user} size={size} disablePresence={disable_presence} status={status} isMobile={is_mobile}
            forceAnimate={force_animate} isTyping={is_typing} showOffline={show_offline} className={class_name}
            isClickable={is_clickable} disableStatusTooltip={disable_status_tooltip} avatarUrl={avatar_url}
            hoverAvatarUrl={hover_avatar_url} guildId={guild_id} mediaSize={media_size} animateStatusCutout={true} />
    }
}
