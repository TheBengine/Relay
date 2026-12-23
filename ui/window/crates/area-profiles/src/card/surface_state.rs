// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/hooks/useUserProfileSurfaceState.ts, useUserProfileHoverPreload.ts,
// useAutoplayExpandedProfileAnimations.ts and user/components/profile/useProfileCardDisplayState.ts

use base::constants::media_proxy_asset_sizes::MEDIA_PROXY_PROFILE_BANNER_SIZE_POPOUT;
use base::wire::UserProfile;
use base::Id;
use shared::use_animated_media_playback::use_animated_media_playback_allowed;
use state::theme::accent_color_utils::get_user_accent_color;
use state::user::profile::Profile;
use state::user::profile_display_utils::*;
use state::user::user_profile_commands;
use state::{user_profile, User};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use view::prelude::*;

const HOVER_PRELOAD_DELAY_MS: i32 = 220;

#[derive(Clone, PartialEq)]
pub struct SurfaceState {
    pub profile: Option<Rc<Profile>>,
    pub load_error: bool,
    pub is_loading: bool,
}
impl SurfaceState {
    fn known(profile: Rc<Profile>) -> Self {
        Self { profile: Some(profile), load_error: false, is_loading: false }
    }
    pub fn shows_skeleton(&self) -> bool {
        self.is_loading && self.profile.is_none()
    }
}

/// The profile, asked for when it is not known. `fallback` shows when `enabled` is off or the server has no answer.
pub fn use_user_profile_surface_state(user_id: Id, guild_id: Option<Id>, enabled: bool, fallback: Rc<Profile>) -> SurfaceState {
    let look = with!((fallback) move || {
        let known = if enabled { untracked(|| user_profile().get_profile(user_id, guild_id)) } else { Some(fallback) };
        known.map_or(SurfaceState { profile: None, load_error: false, is_loading: true }, SurfaceState::known)
    });
    let state = use_state(look.clone());
    use_effect((enabled, fallback.clone(), guild_id, user_id), move || {
        let now = look();
        let is_loading = now.is_loading;
        state.set(now);
        let cancelled = Rc::new(std::cell::Cell::new(false));
        if is_loading {
            view::spawn(with!((cancelled) async move {
                let answer = user_profile_commands::fetch(user_id, guild_id).await;
                if cancelled.get() {
                    return;
                }
                state.set(match answer {
                    Ok(profile) => SurfaceState::known(profile),
                    Err(_) => {
                        let known = untracked(|| user_profile().get_profile(user_id, guild_id));
                        SurfaceState { load_error: true, ..SurfaceState::known(known.unwrap_or(fallback)) }
                    }
                });
            }));
        }
        move || cancelled.set(true)
    });
    state.get()
}

/// Asks for a profile when the pointer has stayed for a moment on what opens it.
#[derive(Clone)]
pub struct HoverPreload {
    pub schedule: Callback,
    pub cancel: Callback,
}
pub fn use_user_profile_hover_preload(user_id: Id, guild_id: Option<Id>, enabled: bool) -> HoverPreload {
    let timer = use_ref(|| None::<Timer>);
    use_effect((enabled, guild_id, user_id), move || move || drop(timer.take()));
    let may = move || enabled && untracked(user_profile_commands::can_open_user_profile_surface);
    HoverPreload {
        schedule: Callback::new(move |()| {
            if may() {
                timer.set(Some(Timer::after(HOVER_PRELOAD_DELAY_MS, move || {
                    if may() {
                        view::spawn(async move {
                            let _ = user_profile_commands::fetch(user_id, guild_id).await;
                        });
                    }
                })));
            }
        }),
        cancel: Callback::new(move |()| drop(timer.take())),
    }
}

pub fn use_autoplay_expanded_profile_animations() -> bool {
    use_animated_media_playback_allowed(true, true) && !accessibility().use_reduced_motion()
}

#[derive(Clone, PartialEq)]
pub struct CardDisplay {
    pub avatar: ProfileAvatarUrls,
    pub banner: ProfileBannerUrls,
    pub accent_color: Str,
    pub profile_data: Option<UserProfile>,
}

/// `accent_user`: whose colour counts, when it is not the one in `context`. `banner_size`: `None` is that of the small profile.
pub fn profile_card_display(
    context: &ProfileDisplayContext,
    overrides: &ProfilePreviewOverrides,
    accent_user: Option<&User>,
    banner_size: Option<u32>,
) -> CardDisplay {
    let profile_data = context.profile.as_ref().map(|profile| profile.get_effective_profile());
    let accent_color = profile_data.as_ref().and_then(|data| data.accent_color);
    CardDisplay {
        avatar: get_profile_avatar_urls(context, overrides, None),
        banner: get_profile_banner_urls(context, overrides, Some(banner_size.unwrap_or(MEDIA_PROXY_PROFILE_BANNER_SIZE_POPOUT))),
        accent_color: get_user_accent_color(accent_user.unwrap_or(&context.user), accent_color),
        profile_data,
    }
}

/// What stands for a person whose picture was taken away.
pub fn default_picture(user: &User) -> Str {
    state::user::avatar_utils::get_user_avatar_url(user.id, None, false, None)
}
