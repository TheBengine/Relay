// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/MockAvatar.tsx

use state::app::app_constants::get_status_type_label;
use state::user::avatar_utils::get_default_avatar_url_for_index;
use ui::components::BaseAvatar;
use view::prelude::*;

/// An avatar of nobody, for previews.
#[component]
pub fn MockAvatar(
    size: f64,
    avatar_url: Option<Str>,
    hover_avatar_url: Option<Str>,
    status: Option<Str>,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    #[default("Mock User")] user_tag: Str,
    disable_status_tooltip: bool,
    should_play_animated: bool,
    is_mobile_status: bool,
    #[rest] rest: Attrs,
) -> Node {
    let attrs = Attrs::new().set("data-flx", "ui.mock-avatar.base-avatar").merge(rest);
    jsx! {
        <BaseAvatar
            size={size}
            avatarUrl={avatar_url.unwrap_or_else(|| get_default_avatar_url_for_index(0))}
            hoverAvatarUrl={hover_avatar_url}
            statusLabel={status.as_deref().map(get_status_type_label)}
            status={status}
            shouldPlayAnimated={should_play_animated}
            isTyping={is_typing}
            showOffline={show_offline}
            className={class_name}
            isClickable={is_clickable}
            userTag={user_tag}
            disableStatusTooltip={disable_status_tooltip}
            isMobileStatus={is_mobile_status}
            {..attrs}
        />
    }
}
