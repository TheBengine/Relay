// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/avatars/AvatarWithPresence.tsx

use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::{tr, Id};
use css::AvatarWithPresence as styles;
use icons::{MicrophoneSlashIcon, SpeakerSlashIcon, Weight};
use state::user::avatar_utils;
use state::{guild_members, User};
use std::rc::Rc;
use ui::components::BaseAvatar;
use ui::utils::image_cache_utils::load_image;
use ui_base::accessibility::accessibility;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

/// A person in a call: a ring while they speak, a sign when they cannot be heard or cannot hear.
#[component]
pub fn AvatarWithPresence(
    user: Rc<User>,
    size: u32,
    speaking: bool,
    muted: bool,
    deafened: bool,
    class_name: Option<Str>,
    aria_label: Option<Str>,
    guild_id: Option<Id>,
) -> Node {
    let member = guild_id.and_then(|guild| Some((guild, guild_members().get_member(guild, user.id)?)));
    let request_size = f64::from(size) * app_rem_scale();
    let resolve = |animated: bool| match &member {
        Some((guild, member)) => avatar_utils::get_guild_member_display_avatar_url(
            *guild,
            user.id,
            user.avatar.as_deref(),
            member.avatar.as_deref(),
            member.is_avatar_unset(),
            animated,
            Some(request_size),
        ),
        None => avatar_utils::get_user_avatar_url(user.id, user.avatar.as_deref(), animated, Some(request_size)),
    };
    let shown_hash = match &member {
        Some((_, member)) if member.is_avatar_unset() => None,
        Some((_, member)) => member.avatar.clone().or_else(|| user.avatar.clone()),
        None => user.avatar.clone(),
    };
    let is_animatable = shown_hash.is_some_and(|hash| avatar_utils::parse_avatar_hash(&hash).0);
    let still = resolve(false);
    let moving = is_animatable.then(|| resolve(true)).filter(|moving| *moving != still);
    let may_animate = use_should_animate(
        ShouldAnimateKind::Avatar,
        is_animatable,
        speaking && !accessibility().use_reduced_motion(),
        false,
    );
    let wants_moving = moving.is_some() && speaking && may_animate;
    let loaded = use_state(|| None::<Str>);
    use_effect((moving.clone(), wants_moving), with!((moving) move || {
        let url = moving.clone().filter(|_| wants_moving)?;
        Some(load_image(&url.clone(), move || loaded.set(Some(url.clone())), || ()))
    }));
    let is_loaded = moving.is_some() && loaded.get() == moving;
    let (badge, badge_label) = if deafened {
        let icon = jsx! {
            <SpeakerSlashIcon weight={Weight::Fill} aria-hidden className={styles::voiceIndicatorIcon}
                data-flx="ui.avatars.avatar-with-presence.voice-indicator-icon" />
        };
        (icon, Some(tr!("Deafened")))
    } else if muted {
        let icon = jsx! {
            <MicrophoneSlashIcon weight={Weight::Fill} aria-hidden className={styles::voiceIndicatorIcon}
                data-flx="ui.avatars.avatar-with-presence.voice-indicator-icon--2" />
        };
        (icon, Some(tr!("Muted")))
    } else {
        (Node::Empty, None)
    };
    jsx! {
        <BaseAvatar
            size={f64::from(size)}
            avatarUrl={still}
            hoverAvatarUrl={moving.filter(|_| is_loaded)}
            shouldPlayAnimated={wants_moving && is_loaded}
            className={cx![styles::container, speaking.then_some(styles::containerSpeaking), class_name]}
            userTag={aria_label.unwrap_or_else(|| user.display_name())}
            disableStatusTooltip={true}
            customStatusBadge={badge}
            customStatusBadgeColor="var(--status-danger)"
            customStatusBadgeLabel={badge_label}
            customStatusBadgeMaskId="flx-mask-presence-online"
            customStatusBadgeScale={1.5}
            customStatusBadgeMaxSizeRatio={0.36}
            customStatusBadgeCutoutPaddingScale={1.35}
            data-flx="ui.avatars.avatar-with-presence.container"
        />
    }
}
