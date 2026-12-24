// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/user_profile_modal/ProfileMediaHeader.tsx

use crate::card::surface_geometry::{
    avatar_status_border, modal_banner_avatar_cutout, modal_geometry_style, MODAL_AVATAR_LEFT, MODAL_AVATAR_SIZE,
};
use crate::menus::{get_user_menu_avatar_url, get_user_menu_banner_url, UserImageMenuItems};
use base::constants::media_proxy_asset_sizes::{MEDIA_PROXY_AVATAR_SIZE_PROFILE, MEDIA_PROXY_PROFILE_BANNER_SIZE_MODAL};
use base::tr;
use css::UserProfileModal as styles;
use shared::avatars::StatusAwareAvatar;
use shared::gif_indicator::GifIndicator;
use shared::use_animated_image_url::use_animated_image_url;
use shared::use_should_animate::ShouldAnimateKind;
use state::user::profile_display_utils::*;
use ui::commands::context_menu_commands;
use ui_base::focus_ring::FocusRing;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

const DEFAULT_SCALE: f64 = 1.0666667;

fn is_keyboard_context_menu_trigger(event: &KeyboardEvent) -> bool {
    let key = event.key();
    ui_base::utils::keyboard_utils::is_keyboard_activation_key(&key) || key == "ContextMenu" || (event.shift_key() && key == "F10")
}

/// The width in pixels: the picture of the person grows with the banner.
fn use_banner_width(banner: Ref<Option<HtmlElement>>) -> Option<f64> {
    let width = use_state(|| None::<f64>);
    use_layout_effect((), move || {
        let element = banner.get()?;
        width.set(Some(element.get_bounding_client_rect().width()));
        Some(ResizeWatch::new(&[&element], move |entries| {
            if let Some(entry) = entries.first() {
                width.set(Some(entry.content_rect().width()));
            }
        }))
    });
    width.get()
}

/// The menu on one of the two pictures, for the mouse and for the keys; nothing without a picture of the person's own.
fn menu_of(avatar: Option<Str>, banner: Option<Str>) -> Attrs {
    if avatar.is_none() && banner.is_none() {
        return Attrs::new();
    }
    let label = if avatar.is_some() { tr!("Open avatar options") } else { tr!("Open banner options") };
    let menu = move |on_close: Callback| jsx! { <UserImageMenuItems avatarUrl={&avatar} bannerUrl={&banner} onClose={on_close} /> };
    let with_mouse = with!((menu) move |event: MouseEvent| {
        context_menu_commands::open_from_event(&event, menu.clone(), Default::default());
    });
    let with_keys = move |event: KeyboardEvent| {
        if is_keyboard_context_menu_trigger(&event) {
            event.prevent_default();
            event.stop_propagation();
            context_menu_commands::open_for_element(&event.current(), menu.clone(), None, Default::default());
        }
    };
    Attrs::new().on("contextmenu", with_mouse).on("keydown", with_keys).set("role", "button").set("tabindex", 0).set("aria-label", label)
}

#[component]
pub fn ProfileMediaHeader(
    context: ProfileDisplayContext,
    overrides: ProfilePreviewOverrides,
    banner_color: Str,
    hides_banner: bool,
    actions: Node,
) -> Node {
    let flx = |part: &str| format!("user.user-profile-modal.profile-media-header.{part}");
    let mask_id: Str = format!("uid_{}", use_id().replace(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-', "")).into();
    let cutout = modal_banner_avatar_cutout();
    let avatar = get_profile_avatar_urls(&context, &overrides, Some(MEDIA_PROXY_AVATAR_SIZE_PROFILE));
    let banner = if hides_banner {
        ProfileBannerUrls::default()
    } else {
        get_profile_banner_urls(&context, &overrides, Some(MEDIA_PROXY_PROFILE_BANNER_SIZE_MODAL))
    };
    let picture = use_animated_image_url(banner.banner_url, banner.hover_banner_url, ShouldAnimateKind::Gif, None, false);
    let banner_ref = use_ref(|| None::<HtmlElement>);
    let scale = use_banner_width(banner_ref).unwrap_or(cutout.width * DEFAULT_SCALE) / cutout.width;
    let px = |value: f64| format!("{}px", value * scale);
    let border = avatar_status_border(MODAL_AVATAR_SIZE);
    let avatar_style = style! {
        "top" => px(-(MODAL_AVATAR_SIZE / 2.0 + border)),
        "inset-inline-start" => px(MODAL_AVATAR_LEFT),
        "border-width" => px(border),
    };
    let banner_style = style! {
        "background-color" => banner_color,
        "background-image" => picture.image_url.map(|url| format!("url({url})")),
    };
    let avatar_menu = menu_of(get_user_menu_avatar_url(&context, &overrides), None);
    let still = avatar.avatar_url.clone().unwrap_or_else(|| crate::card::surface_state::default_picture(&context.user));
    let banner_menu = menu_of(None, get_user_menu_banner_url(&context, &overrides));
    let banner_menu = banner_menu.refer(picture.hover_ref);
    jsx! {
        <header style={modal_geometry_style()} data-flx={flx("header")}>
            <FocusRing enabled={banner_menu.get("role").is_some()}>
                <div ref={banner_ref} className={styles::bannerContainer} data-flx={flx("button.image-key-down")} {..banner_menu}>
                    <svg className={styles::bannerMask} viewBox={cutout.view_box()} preserveAspectRatio="none" data-flx={flx("svg")}>
                        <mask id={&mask_id} data-flx={flx("mask")}>
                            <rect fill="white" x="0" y="0" width={cutout.width} height={cutout.height} data-flx={flx("rect")} />
                            <circle fill="black" cx={cutout.cx()} cy={cutout.cy} r={cutout.r} data-flx={flx("circle")} />
                        </mask>
                        <foreignObject x="0" y="0" width={cutout.width} height={cutout.height} overflow="visible"
                            mask={format!("url(#{mask_id})")} data-flx={flx("foreign-object")}>
                            <div className={styles::bannerImage} style={banner_style} data-flx={flx("div")} />
                        </foreignObject>
                    </svg>
                    {picture.show_gif_indicator.then(|| jsx! { <GifIndicator /> })}
                </div>
            </FocusRing>
            <div className={styles::headerContainer} data-flx={flx("div--3")}>
                <FocusRing enabled={avatar_menu.get("role").is_some()} ringClassName={styles::avatarFocusRing}>
                    <div className={styles::avatarContainer} style={avatar_style} data-flx={flx("button.image-key-down--2")} {..avatar_menu}>
                        <StatusAwareAvatar size={MODAL_AVATAR_SIZE as u32} exactSize={MODAL_AVATAR_SIZE * scale / app_rem_scale()}
                            user={context.user} avatarUrl={still} hoverAvatarUrl={avatar.hover_avatar_url.unwrap_or_default()}
                            forceAnimate forceAnimateIgnoringSettings />
                    </div>
                </FocusRing>
                <div className={styles::actionButtonsContainer} data-flx={flx("div--5")}>{actions}</div>
            </div>
        </header>
    }
}
