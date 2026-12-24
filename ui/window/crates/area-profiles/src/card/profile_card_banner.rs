// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/profile/profile_card/ProfileCardBanner.tsx

use super::surface_geometry::{popout_banner_avatar_cutout, POPOUT_BANNER_HEIGHT, POPOUT_HEADER_HEIGHT};
use base::tr;
use css::ProfileCardBanner as styles;
use shared::avatars::StatusAwareAvatar;
use shared::gif_indicator::GifIndicator;
use shared::use_animated_image_url::use_animated_image_url;
use shared::use_should_animate::ShouldAnimateKind;
use state::user::profile_display_utils::{ProfileAvatarUrls, ProfileBannerUrls};
use state::User;
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn ProfileCardBanner(
    banner: ProfileBannerUrls,
    banner_color: Str,
    user: Rc<User>,
    avatar: ProfileAvatarUrls,
    disable_presence: bool,
    #[default(true)] is_clickable: bool,
    on_avatar_click: Option<Callback>,
    on_avatar_context_menu: Option<Callback<MouseEvent>>,
    on_banner_context_menu: Option<Callback<MouseEvent>>,
) -> Node {
    let mask_id: Str = format!("uid_{}", use_id().replace(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-', "")).into();
    let cutout = popout_banner_avatar_cutout();
    let picture = use_animated_image_url(banner.banner_url, banner.hover_banner_url, ShouldAnimateKind::Gif, None, false);
    let banner_style = style! {
        "height" => "100%",
        "background-color" => banner_color,
        "background-image" => picture.image_url.map(|url| format!("url({url})")),
    };
    let opens = on_avatar_click.is_some();
    let still = avatar.avatar_url.unwrap_or_else(|| crate::card::surface_state::default_picture(&user));
    jsx! {
        <header className={styles::headerSection} style={style! { "height" => rem_from_px(POPOUT_HEADER_HEIGHT) }}
            data-flx="user.profile.profile-card.profile-card-banner.header-section">
            <div ref={picture.hover_ref} role="group" className={styles::bannerWrapper}
                style={style! { "min-height" => rem_from_px(POPOUT_BANNER_HEIGHT) }} onContextMenu={on_banner_context_menu}
                data-flx="user.profile.profile-card.profile-card-banner.banner-wrapper.banner-context-menu">
                <svg className={styles::bannerMask} viewBox={cutout.view_box()} preserveAspectRatio="none"
                    data-flx="user.profile.profile-card.profile-card-banner.banner-mask">
                    <mask id={&mask_id} data-flx="user.profile.profile-card.profile-card-banner.mask">
                        <rect fill="white" x="0" y="0" width={cutout.width} height={cutout.height}
                            data-flx="user.profile.profile-card.profile-card-banner.rect" />
                        <circle fill="black" cx={cutout.cx()} cy={cutout.cy} r={cutout.r}
                            data-flx="user.profile.profile-card.profile-card-banner.circle" />
                    </mask>
                    <foreignObject x="0" y="0" width={cutout.width} height={cutout.height} overflow="visible"
                        mask={format!("url(#{mask_id})")} data-flx="user.profile.profile-card.profile-card-banner.foreign-object">
                        <div className={styles::banner} style={banner_style} data-flx="user.profile.profile-card.profile-card-banner.banner" />
                    </foreignObject>
                </svg>
                {picture.show_gif_indicator.then(|| jsx! { <GifIndicator /> })}
            </div>
            <FocusRing offset={-2}>
                <button type="button" onClick={on_avatar_click} onContextMenu={on_avatar_context_menu} className={styles::avatarButton}
                    aria-label={opens.then(|| tr!("View profile"))} aria-hidden={(!opens).then_some("true")}
                    tabIndex={(!opens).then_some(-1)} data-flx="user.profile.profile-card.profile-card-banner.avatar-button.avatar-click">
                    <StatusAwareAvatar
                        size={80}
                        user={user}
                        avatarUrl={still}
                        hoverAvatarUrl={avatar.hover_avatar_url.unwrap_or_default()}
                        disablePresence={disable_presence}
                        isClickable={is_clickable}
                        forceAnimate
                        forceAnimateIgnoringSettings
                    />
                </button>
            </FocusRing>
        </header>
    }
}
