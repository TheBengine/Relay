// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Avatar.tsx and StatusAwareAvatar.tsx

pub use crate::avatars::{Avatar, StatusAwareAvatar};
use base::Id;
use state::User;
use std::rc::Rc;
use view::prelude::*;

/// In lists the status goes in and out softly.
#[component]
pub fn ListStatusAwareAvatar(
    user: Option<Rc<User>>,
    size: u32,
    force_animate: bool,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    disable_presence: bool,
    disable_status_tooltip: bool,
    guild_id: Option<Id>,
    status: Option<Str>,
    is_mobile: Option<bool>,
) -> Node {
    jsx! {
        <StatusAwareAvatar
            user={user}
            size={size}
            forceAnimate={force_animate}
            isTyping={is_typing}
            showOffline={show_offline}
            className={class_name}
            isClickable={is_clickable}
            disablePresence={disable_presence}
            disableStatusTooltip={disable_status_tooltip}
            guildId={guild_id}
            status={status}
            isMobile={is_mobile}
            animateStatusCutout={true}
        />
    }
}
