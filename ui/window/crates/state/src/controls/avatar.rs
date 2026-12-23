// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Avatar.tsx

use super::use_hover::use_hover;
use super::use_should_animate::{use_should_animate, ShouldAnimateKind};
use crate::user::{avatar_utils, nickname_utils};
use crate::{guild_members, users, User};
use base::Id;
use std::rc::Rc;
use ui::components::BaseAvatar;
use ui::utils::image_cache_utils::load_image;
use ui::utils::status_types::{normalize_status, status_type_label};
use ui_base::theme::rem_from_px::rem_scale;
use view::prelude::*;

/// A person's picture, with the one they have in a community if `guild_id` says which. It moves under the pointer.
#[component]
pub fn Avatar(
    user: Rc<User>,
    size: f64,
    status: Option<Str>,
    is_mobile_status: bool,
    force_animate: bool,
    force_animate_ignoring_settings: bool,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    disable_status_tooltip: bool,
    /// `Some("")`: the picture everybody has who chose none.
    avatar_url: Option<Str>,
    hover_avatar_url: Option<Str>,
    guild_id: Option<Id>,
    media_size: Option<f64>,
    animate_status_cutout: bool,
    #[rest] rest: Attrs,
) -> Node {
    let branding = avatar_utils::get_system_user_branding_avatar_url(user.id);
    let member = guild_id.and_then(|guild| Some((guild, guild_members().get_member(guild, user.id)?)));
    let request_size = Some(media_size.unwrap_or_else(|| size * rem_scale(&dom::document())));
    let url_of = |given: Option<Str>, animated: bool| {
        given.or_else(|| branding.clone()).unwrap_or_else(|| {
            let avatar = user.avatar.as_deref();
            match &member {
                Some((guild, member)) => avatar_utils::get_guild_member_display_avatar_url(
                    *guild,
                    user.id,
                    avatar,
                    member.avatar.as_deref(),
                    member.is_avatar_unset(),
                    animated,
                    request_size,
                ),
                None => avatar_utils::get_user_avatar_url(user.id, avatar, animated, request_size),
            }
        })
    };
    let still_url = url_of(avatar_url, false);
    let moving_url = url_of(hover_avatar_url, true);

    let has_moving = !moving_url.is_empty() && moving_url != still_url;
    let (hover_ref, is_hovering) = use_hover();
    let is_touched = has_moving && (is_hovering || force_animate || force_animate_ignoring_settings);
    let animation_allowed = use_should_animate(ShouldAnimateKind::Avatar, has_moving, is_touched, false);
    let autoplays_inline = animation_allowed && force_animate_ignoring_settings;
    let wants_moving = has_moving && animation_allowed;
    let requested_url = use_state(|| wants_moving.then(|| moving_url.clone()));
    use_effect(
        (wants_moving, moving_url.clone()),
        with!((moving_url) move || {
            if wants_moving {
                requested_url.set(Some(moving_url));
            }
        }),
    );
    let needs_moving = has_moving && (animation_allowed || requested_url.get().as_ref() == Some(&moving_url));
    let loads_beside = needs_moving && !autoplays_inline;
    let loaded_still = use_state(|| None::<Str>);
    let loaded_moving = use_state(|| None::<Str>);
    let image_loaded = use_callback(
        (still_url.clone(), moving_url.clone()),
        with!((still_url, moving_url) move |loaded: Str| {
            if loaded == still_url {
                loaded_still.set(Some(loaded));
            } else if loaded == moving_url {
                loaded_moving.set(Some(loaded));
            }
        }),
    );
    use_effect(
        (moving_url.clone(), loads_beside),
        with!((moving_url) move || {
            loads_beside.then(|| {
                load_image(&moving_url, with!((moving_url) move || loaded_moving.set(Some(moving_url.clone()))), || ())
            })
        }),
    );
    let both_loaded =
        loaded_still.get().as_ref() == Some(&still_url) && loaded_moving.get().as_ref() == Some(&moving_url);

    let shown_url =
        if still_url.is_empty() { avatar_utils::get_user_avatar_url(user.id, None, false, None) } else { still_url };
    let yes = |is: bool| is.then_some("true");
    jsx! {
        <BaseAvatar
            ref={hover_ref}
            size={size}
            avatarUrl={shown_url}
            hoverAvatarUrl={needs_moving.then_some(moving_url)}
            onImageLoaded={image_loaded}
            status={status.clone()}
            isMobileStatus={is_mobile_status}
            showSkeleton={true}
            shouldPlayAnimated={wants_moving && both_loaded}
            forceAnimatedPlayback={autoplays_inline}
            isTyping={is_typing}
            showOffline={show_offline}
            className={class_name}
            isClickable={is_clickable}
            userTag={nickname_utils::format_user_tag_for_streamer_mode(&user)}
            statusLabel={status.as_deref().map(status_type_label)}
            disableStatusTooltip={disable_status_tooltip}
            animateStatusCutout={animate_status_cutout}
            data-flx="ui.avatar.avatar-component.base-avatar"
            data-flx-user-id={user.id.to_string()}
            data-flx-user-username={nickname_utils::format_name_for_streamer_mode(&user.username)}
            data-flx-user-name={nickname_utils::get_nickname(&user, guild_id, None)}
            data-flx-user-bot={yes(user.bot)}
            data-flx-user-self={yes(users().current_user_id() == Some(user.id))}
            data-flx-guild-id={guild_id.map(|guild| guild.to_string())}
            data-flx-size={size.to_string()}
            data-flx-status={status.as_deref().map(normalize_status)}
            data-flx-typing={yes(is_typing)}
            data-flx-clickable={yes(is_clickable)}
            data-flx-mobile-status={yes(is_mobile_status)}
            {..rest}
        />
    }
}
