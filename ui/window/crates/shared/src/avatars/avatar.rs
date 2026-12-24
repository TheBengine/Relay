// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Avatar.tsx

use super::{display_avatar_url, use_loaded_picture};
use crate::use_hover::use_hover;
use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::Id;
use state::app::app_constants::get_status_type_label;
use state::user::avatar_utils::{get_system_user_branding_avatar_url};
use state::user::nickname_utils::{
    format_name_for_streamer_mode, format_user_tag_for_streamer_mode, get_nickname, NameScope,
};
use state::User;
use std::rc::Rc;
use ui::components::BaseAvatar;
use ui::utils::app_zoom::app_rem_scale;
use ui::utils::status_types::normalize_status;
use view::prelude::*;

/// `avatar_url` and `hover_avatar_url` stand in place of what the stores say. The source's `hoverAvatarUrl={null}`,
/// nothing that moves, is an empty text here.
#[component]
pub fn Avatar(
    user: Rc<User>,
    size: u32,
    /// Stands in place of `size` where it is no whole number.
    exact_size: Option<f64>,
    status: Option<Str>,
    is_mobile_status: bool,
    force_animate: bool,
    force_animate_ignoring_settings: bool,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    disable_status_tooltip: bool,
    avatar_url: Option<Str>,
    hover_avatar_url: Option<Str>,
    guild_id: Option<Id>,
    media_size: Option<u32>,
    animate_status_cutout: bool,
    #[rest] rest: Attrs,
) -> Node {
    let size = exact_size.unwrap_or(f64::from(size));
    let system_avatar_url = get_system_user_branding_avatar_url(user.id);
    let member = guild_id.and_then(|guild| state::guild_members().get_member(guild, user.id));
    let request_size = media_size.map_or_else(|| size * app_rem_scale(), f64::from);
    let url = |given: Option<Str>, animated: bool| {
        given
            .or_else(|| system_avatar_url.clone())
            .unwrap_or_else(|| display_avatar_url(&user, member.as_deref(), animated, request_size))
    };
    let avatar_url = url(avatar_url, false);
    let hover_avatar_url = Some(url(hover_avatar_url, true)).filter(|url| !url.is_empty() && *url != avatar_url);
    let has_distinct_hover_avatar = hover_avatar_url.is_some();

    let (hover_ref, is_hovering) = use_hover();
    let animation_allowed = use_should_animate(
        ShouldAnimateKind::Avatar,
        has_distinct_hover_avatar,
        has_distinct_hover_avatar && (is_hovering || force_animate || force_animate_ignoring_settings),
        false,
    );
    let inline_autoplay_allowed = animation_allowed && force_animate_ignoring_settings;
    let requested = use_state(|| hover_avatar_url.clone().filter(|_| animation_allowed));
    use_effect(
        (animation_allowed, hover_avatar_url.clone()),
        with!((hover_avatar_url) move || {
            if animation_allowed && hover_avatar_url.is_some() {
                requested.set(hover_avatar_url);
            }
        }),
    );
    let is_animated_needed = has_distinct_hover_avatar && (animation_allowed || requested.get() == hover_avatar_url);
    let renders_animated_inline = is_animated_needed && inline_autoplay_allowed;
    let loaded_static = use_state(|| None::<Str>);
    let (is_animated_loaded, animated_has_come) =
        use_loaded_picture(hover_avatar_url.clone(), is_animated_needed && !renders_animated_inline);
    let image_loaded = with!((avatar_url, hover_avatar_url) move |url: Str| {
        if url == avatar_url {
            loaded_static.set(Some(url));
        } else if Some(&url) == hover_avatar_url.as_ref() {
            animated_has_come.call(url);
        }
    });
    let is_static_loaded = loaded_static.get().as_ref() == Some(&avatar_url);
    let should_play_animated = animation_allowed && is_animated_loaded && is_static_loaded;

    let said = |on: bool| on.then_some("true");
    let attrs = Attrs::new()
        .refer(hover_ref)
        .set("data-flx", "ui.avatar.avatar-component.base-avatar")
        .set("data-flx-user-id", user.id.to_string())
        .set("data-flx-user-username", format_name_for_streamer_mode(&user.username))
        .set("data-flx-user-name", get_nickname(&user, guild_id.map_or(NameScope::NoGuild, NameScope::Guild), None))
        .set("data-flx-user-bot", said(user.bot))
        .set("data-flx-user-self", said(state::users().current_user_id() == Some(user.id)))
        .set("data-flx-guild-id", guild_id.map(|guild| guild.to_string()))
        .set("data-flx-size", size.to_string())
        .set("data-flx-status", status.as_deref().map(normalize_status))
        .set("data-flx-typing", said(is_typing))
        .set("data-flx-clickable", said(is_clickable))
        .set("data-flx-mobile-status", said(is_mobile_status))
        .merge(rest);
    jsx! {
        <BaseAvatar
            size={size}
            avatarUrl={avatar_url}
            hoverAvatarUrl={hover_avatar_url.filter(|_| is_animated_needed)}
            onImageLoaded={image_loaded}
            isMobileStatus={is_mobile_status}
            showSkeleton
            shouldPlayAnimated={should_play_animated}
            forceAnimatedPlayback={inline_autoplay_allowed}
            isTyping={is_typing}
            showOffline={show_offline}
            className={class_name}
            isClickable={is_clickable}
            userTag={format_user_tag_for_streamer_mode(&user)}
            statusLabel={status.as_deref().map(get_status_type_label)}
            status={status}
            disableStatusTooltip={disable_status_tooltip}
            animateStatusCutout={animate_status_cutout}
            {..attrs}
        />
    }
}
