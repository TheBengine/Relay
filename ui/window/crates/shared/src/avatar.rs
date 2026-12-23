// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Avatar.tsx and StatusAwareAvatar.tsx

use crate::use_hover::use_hover;
use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::constants::status_constants::status_types;
use base::Id;
use state::user::{avatar_utils, nickname_utils};
use state::{guild_members, presence, transient_presence, users, User};
use std::rc::Rc;
use ui::components::BaseAvatar;
use ui::utils::image_cache_utils::load_image;
use ui::utils::status_types::{normalize_status, status_type_label};
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

/// `avatar_url`, `hover_avatar_url`: in place of the person's own; `Some(None)` is the source's `null`.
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
    avatar_url: Option<Option<Str>>,
    hover_avatar_url: Option<Option<Str>>,
    guild_id: Option<Id>,
    media_size: Option<u32>,
    animate_status_cutout: bool,
    #[rest] rest: Attrs,
) -> Node {
    let id = user.id;
    let size = exact_size.unwrap_or(f64::from(size));
    let member = guild_id.and_then(|guild| Some((guild, guild_members().get_member(guild, id)?)));
    let request_size = media_size.map_or_else(|| size * app_rem_scale(), f64::from);
    let url = |own: Option<Option<Str>>, animated: bool| {
        if let Some(own) = own {
            return own;
        }
        if let Some(system) = avatar_utils::get_system_user_branding_avatar_url(id) {
            return Some(system);
        }
        Some(match &member {
            Some((guild, member)) => avatar_utils::get_guild_member_display_avatar_url(
                *guild,
                id,
                user.avatar.as_deref(),
                member.avatar.as_deref(),
                member.is_avatar_unset(),
                animated,
                Some(request_size),
            ),
            None => avatar_utils::get_user_avatar_url(id, user.avatar.as_deref(), animated, Some(request_size)),
        })
    };
    let (still, moving) = (url(avatar_url, false), url(hover_avatar_url, true));
    let moving = moving.filter(|moving| !moving.is_empty() && Some(moving) != still.as_ref());
    let (hover_ref, is_hovering) = use_hover();
    let is_interacting = moving.is_some() && (is_hovering || force_animate || force_animate_ignoring_settings);
    let allowed = use_should_animate(ShouldAnimateKind::Avatar, moving.is_some(), is_interacting, false);
    let inline_allowed = allowed && force_animate_ignoring_settings;
    let requested = use_state(|| moving.clone().filter(|_| allowed));
    use_effect((moving.clone(), allowed), with!((moving) move || {
        if allowed {
            requested.set(moving.clone());
        }
    }));
    let is_needed = moving.is_some() && (allowed || requested.get() == moving);
    let loaded_still = use_state(|| None::<Str>);
    let loaded_moving = use_state(|| None::<Str>);
    let on_image_loaded = use_callback((still.clone(), moving.clone()), with!((still, moving) move |url: Str| {
        if Some(&url) == still.as_ref() {
            loaded_still.set(Some(url));
        } else if Some(&url) == moving.as_ref() {
            loaded_moving.set(Some(url));
        }
    }));
    let loads_apart = is_needed && !inline_allowed;
    use_effect((moving.clone(), loads_apart), with!((moving) move || {
        let url = moving.clone().filter(|_| loads_apart)?;
        Some(load_image(&url.clone(), move || loaded_moving.set(Some(url.clone())), || ()))
    }));
    let is_still_loaded = still.is_some() && loaded_still.get() == still;
    let plays = allowed && loaded_moving.get() == moving;
    let status_label = status.as_deref().map(status_type_label);
    let shown = still.unwrap_or_else(|| avatar_utils::get_user_avatar_url(id, None, false, None));
    jsx! {
        <BaseAvatar
            ref={hover_ref}
            size={size}
            avatarUrl={shown}
            hoverAvatarUrl={moving.filter(|_| is_needed)}
            onImageLoaded={on_image_loaded}
            status={&status}
            isMobileStatus={is_mobile_status}
            showSkeleton={true}
            shouldPlayAnimated={plays && is_still_loaded}
            forceAnimatedPlayback={inline_allowed}
            isTyping={is_typing}
            showOffline={show_offline}
            className={class_name}
            isClickable={is_clickable}
            userTag={nickname_utils::format_tag_for_streamer_mode(&user.tag())}
            statusLabel={status_label}
            disableStatusTooltip={disable_status_tooltip}
            animateStatusCutout={animate_status_cutout}
            data-flx="ui.avatar.avatar-component.base-avatar"
            data-flx-user-id={id.to_string()}
            data-flx-user-username={nickname_utils::format_name_for_streamer_mode(&user.username)}
            data-flx-user-name={nickname_utils::get_nickname(&user, guild_id, None)}
            data-flx-user-bot={user.bot.then_some("true")}
            data-flx-user-self={(users().current_user_id() == Some(id)).then_some("true")}
            data-flx-guild-id={guild_id.map(|guild| guild.to_string())}
            data-flx-size={size.to_string()}
            data-flx-status={status.as_deref().map(normalize_status)}
            data-flx-typing={is_typing.then_some("true")}
            data-flx-clickable={is_clickable.then_some("true")}
            data-flx-mobile-status={is_mobile_status.then_some("true")}
            {..rest}
        />
    }
}

fn status_with_transient_fallback(user: Id) -> Str {
    let status = presence().get_status(user);
    if status == status_types::OFFLINE { transient_presence().get_status(user) } else { status }
}

/// With the status the person has now; `status` and `is_mobile` stand in place of it.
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
    avatar_url: Option<Option<Str>>,
    hover_avatar_url: Option<Option<Str>>,
    guild_id: Option<Id>,
    media_size: Option<u32>,
    status: Option<Str>,
    is_mobile: Option<bool>,
    animate_status_cutout: bool,
) -> Node {
    let Some(user) = user else { return Node::Empty };
    let shows_presence = !disable_presence && !user.system;
    let status = shows_presence.then(|| status.unwrap_or_else(|| status_with_transient_fallback(user.id)));
    let is_mobile = shows_presence && is_mobile.unwrap_or_else(|| presence().is_mobile(user.id));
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
