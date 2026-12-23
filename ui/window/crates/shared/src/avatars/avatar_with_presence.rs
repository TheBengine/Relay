// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/avatars/AvatarWithPresence.tsx

use super::{display_avatar_url, use_loaded_picture};
use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::{tr, Id};
use css::AvatarWithPresence as styles;
use icons::{MicrophoneSlashIcon, SpeakerSlashIcon};
use state::user::avatar_utils::parse_avatar_hash;
use state::User;
use std::rc::Rc;
use ui::components::BaseAvatar;
use ui::utils::app_zoom::app_rem_scale;
use ui_base::accessibility::accessibility;
use view::prelude::*;

/// Someone in a call: a ring while they speak, and whether they are muted or deafened.
#[component]
pub fn AvatarWithPresence(
    user: Rc<User>,
    size: f64,
    speaking: bool,
    muted: bool,
    deafened: bool,
    class_name: Option<Str>,
    aria_label: Option<Str>,
    guild_id: Option<Id>,
) -> Node {
    let member = guild_id.and_then(|guild| state::guild_members().get_member(guild, user.id));
    let request_size = size * app_rem_scale();
    let url = |animated: bool| display_avatar_url(&user, member.as_deref(), animated, request_size);
    let hash = match &member {
        Some(member) if member.is_avatar_unset() => None,
        Some(member) => member.avatar.as_deref().or(user.avatar.as_deref()),
        None => user.avatar.as_deref(),
    };
    let is_animatable = hash.is_some_and(|hash| parse_avatar_hash(hash).0);
    let src = url(false);
    let hover_src = is_animatable.then(|| url(true)).filter(|url| !url.is_empty() && *url != src);
    let may_animate = use_should_animate(
        ShouldAnimateKind::Avatar,
        is_animatable,
        speaking && !accessibility().use_reduced_motion(),
        false,
    );
    let wants_animated = hover_src.is_some() && speaking && may_animate;
    let (is_animated_loaded, _) = use_loaded_picture(hover_src.clone(), wants_animated);
    let voice_badge = if deafened {
        jsx! {
            <SpeakerSlashIcon weight="fill" aria-hidden={true} className={styles::voiceIndicatorIcon}
                data-flx="ui.avatars.avatar-with-presence.voice-indicator-icon" />
        }
    } else if muted {
        jsx! {
            <MicrophoneSlashIcon weight="fill" aria-hidden={true} className={styles::voiceIndicatorIcon}
                data-flx="ui.avatars.avatar-with-presence.voice-indicator-icon--2" />
        }
    } else {
        Node::Empty
    };
    let voice_badge_label = if deafened { Some(tr!("Deafened")) } else { muted.then(|| tr!("Muted")) };
    jsx! {
        <BaseAvatar
            size={size}
            avatarUrl={src}
            hoverAvatarUrl={hover_src.filter(|_| is_animated_loaded)}
            shouldPlayAnimated={wants_animated && is_animated_loaded}
            className={cx![styles::container, (speaking, styles::containerSpeaking), class_name]}
            userTag={aria_label.unwrap_or_else(|| user.display_name())}
            disableStatusTooltip
            customStatusBadge={voice_badge}
            customStatusBadgeColor="var(--status-danger)"
            customStatusBadgeLabel={voice_badge_label}
            customStatusBadgeMaskId="flx-mask-presence-online"
            customStatusBadgeScale={1.5}
            customStatusBadgeMaxSizeRatio={0.36}
            customStatusBadgeCutoutPaddingScale={1.35}
            data-flx="ui.avatars.avatar-with-presence.container"
        />
    }
}
