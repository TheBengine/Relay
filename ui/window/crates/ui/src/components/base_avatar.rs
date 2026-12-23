// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/BaseAvatar.tsx

use super::avatar_status_box::{custom_avatar_status_box, regular_avatar_status_box, CustomBadgeSize};
use super::avatar_status_layout::{avatar_status_layout, round};
use super::dynamic_avatar_mask::{DynamicAvatarMask, DynamicAvatarMaskKind};
use crate::accessibility::accessibility_store::accessibility;
use crate::constants::avatar_status_geometry::AVATAR_SIZES;
use crate::constants::typing_constants::{TYPING_DOT_GAP_RATIO, TYPING_DOT_SIZE_RATIO};
use crate::theme::rem_from_px;
use crate::utils::image_cache_utils::{has_image, remember_image};
use crate::utils::status_types::{normalize_status, status_type_label};
use crate::utils::use_image_recovery::{use_image_recovery, ImageRecovery};
use crate::Tooltip;
use base::constants::status_constants::status_types::{INVISIBLE, OFFLINE, ONLINE};
use base::tr;
use css::BaseAvatar as styles;
use view::prelude::*;
use view::web::HtmlImageElement;

const PLACEHOLDER_DELAY_MS: i32 = 200;

/// `BootViewport`: was the picture on the screen when the window was closed? The Rust window keeps no such record yet.
fn was_shown_before_restart(_url: &str) -> bool {
    false
}

/// The picture that stands on the screen, and whether what stood in its place goes at once.
#[derive(Clone, PartialEq)]
struct Painted {
    url: Str,
    at_once: bool,
}

/// `custom_status_badge` stands in place of the status, on a ground of `custom_status_badge_color`.
/// `status_label` is said with the status, `user_tag` with a clickable avatar.
#[component]
pub fn BaseAvatar(
    size: f64,
    avatar_url: Str,
    hover_avatar_url: Option<Str>,
    on_image_loaded: Option<Callback<Str>>,
    status: Option<Str>,
    should_play_animated: bool,
    force_animated_playback: bool,
    is_typing: bool,
    #[default(true)] show_offline: bool,
    show_skeleton: bool,
    class_name: Option<Str>,
    is_clickable: bool,
    user_tag: Option<Str>,
    status_label: Option<Str>,
    disable_status_tooltip: bool,
    is_mobile_status: bool,
    animate_status_cutout: bool,
    custom_status_badge: Node,
    custom_status_badge_color: Option<Str>,
    custom_status_badge_label: Option<Str>,
    custom_status_badge_mask_id: Option<Str>,
    #[default(1.25)] custom_status_badge_scale: f64,
    custom_status_badge_max_size_ratio: Option<f64>,
    #[default(1.2)] custom_status_badge_cutout_padding_scale: f64,
    #[rest] rest: Attrs,
) -> Node {
    let dynamic_mask_id = use_id();
    let hover_avatar_url = hover_avatar_url.filter(|url| !url.is_empty());
    let candidate_url =
        hover_avatar_url.filter(|_| should_play_animated || force_animated_playback).unwrap_or(avatar_url);

    let status = status.as_deref().map(normalize_status);
    let shown_status = status.filter(|status| *status != INVISIBLE).unwrap_or(OFFLINE);
    let is_mobile_online = is_mobile_status && shown_status == ONLINE && !is_typing;
    let layout = avatar_status_layout(size, is_mobile_online);
    let has_badge = !custom_status_badge.is_empty();
    let shows_presence = is_typing || (status.is_some() && (show_offline || shown_status != OFFLINE));
    let shows_status = layout.supports_status && (shows_presence || has_badge);
    let shows_badge = layout.supports_status && has_badge && !is_typing;
    let animates_mask = animate_status_cutout && shows_status && !is_mobile_online;
    let reduced_motion = accessibility().use_reduced_motion();

    let ImageRecovery { failed, report_error } = use_image_recovery(candidate_url.clone());
    let was_cached = use_state(|| has_image(&candidate_url) || was_shown_before_restart(&candidate_url)).get();
    let painted =
        use_state(|| was_cached.then(|| Painted { url: candidate_url.clone(), at_once: true }));
    let is_painted = move |url: &Str| {
        untracked(|| painted.with(|painted| painted.as_ref().is_some_and(|painted| painted.url == *url)))
    };
    let image_ref = use_callback(
        (candidate_url.clone(), on_image_loaded.clone()),
        with!((candidate_url, on_image_loaded) move |image: Option<web::Element>| {
            let Some(image) = image.and_then(|image| image.dyn_into::<HtmlImageElement>().ok()) else { return };
            let is_there = image.complete() && image.natural_width() > 0;
            if is_there != is_painted(&candidate_url) {
                painted.set(is_there.then(|| Painted { url: candidate_url.clone(), at_once: true }));
            }
            if let Some(told) = on_image_loaded.as_ref().filter(|_| is_there) {
                told.call(candidate_url.clone());
            }
        }),
    );
    let image_loaded = move |event: AnyEvent| {
        let image: HtmlImageElement = event.current();
        let Some(src) = image.get_attribute("src").filter(|src| !src.is_empty()).map(Str::from) else { return };
        remember_image(&src, &image);
        if !is_painted(&src) {
            painted.set(Some(Painted { url: src.clone(), at_once: false }));
        }
        if let Some(told) = &on_image_loaded {
            told.call(src);
        }
    };
    let painted = painted.get().filter(|painted| painted.url == candidate_url);

    let placeholder_due = use_state(|| false);
    let waits = show_skeleton && !was_cached && painted.is_none() && !placeholder_due.get();
    use_effect(waits, move || {
        waits.then(|| Timer::after(PLACEHOLDER_DELAY_MS, move || placeholder_due.set(true)))
    });
    let has_placeholder = show_skeleton && !was_cached && placeholder_due.get();

    let status_color: Str = custom_status_badge_color
        .filter(|_| shows_badge)
        .unwrap_or_else(|| format!("var(--status-{shown_status})").into());
    let status_box = if shows_badge {
        let badge = CustomBadgeSize {
            scale: custom_status_badge_scale,
            max_size_ratio: custom_status_badge_max_size_ratio,
            cutout_padding_scale: custom_status_badge_cutout_padding_scale,
        };
        custom_avatar_status_box(&layout, size, badge)
    } else {
        regular_avatar_status_box(&layout, is_typing, is_mobile_online)
    };

    let (mask_id, dynamic_kind) = if !shows_status {
        ("flx-mask-avatar-plain".into(), None)
    } else {
        let is_mobile = is_mobile_online && !shows_badge;
        let (notch, kind) = match (is_typing, is_mobile) {
            (true, _) => ("typing", DynamicAvatarMaskKind::Typing),
            (_, true) => ("phone", DynamicAvatarMaskKind::Mobile),
            _ => ("circle", DynamicAvatarMaskKind::Round),
        };
        if (shows_badge || animates_mask) && !is_mobile {
            (dynamic_mask_id, Some(DynamicAvatarMaskKind::Animated))
        } else if AVATAR_SIZES.contains(&size) {
            (Str::from(format!("flx-mask-avatar-notch-{notch}-{size}")), None)
        } else {
            (dynamic_mask_id, Some(kind))
        }
    };
    let mask_url = Str::from(format!("url(#{mask_id})"));

    let badge = shows_status.then(|| {
        let label = if shows_badge {
            custom_status_badge_label.unwrap_or_default()
        } else {
            let own = status_label.clone().filter(|label| !label.is_empty());
            own.or_else(|| status.map(status_type_label)).unwrap_or_default()
        };
        let (tooltip, label) = match (is_typing, label.is_empty()) {
            (true, _) => (None, tr!("Typing indicator")),
            (_, true) => (Some(tr!("Avatar")), tr!("Avatar")),
            _ => (Some(label.clone()), tr!("{label} status", label)),
        };
        let content = if is_typing {
            jsx! {
                <div className={styles::typingBubble} data-flx="ui.base-avatar.div--2">
                    <div className={styles::typingDots} data-flx="ui.base-avatar.div--3">
                        <div className={styles::typingDot} data-flx="ui.base-avatar.div--4" />
                        <div className={styles::typingDot} data-flx="ui.base-avatar.div--5" />
                        <div className={styles::typingDot} data-flx="ui.base-avatar.div--6" />
                    </div>
                </div>
            }
        } else if shows_badge {
            let mask = custom_status_badge_mask_id.unwrap_or("flx-mask-presence-online".into());
            jsx! {
                <span className={styles::customStatusBadge} data-flx="ui.base-avatar.custom-status-badge">
                    <span className={styles::customStatusBadgeBackground} aria-hidden={true}
                        data-flx="ui.base-avatar.custom-status-badge-background">
                        {status_shape(status_color.clone(), &mask)}
                    </span>
                    <span className={styles::customStatusBadgeContent} aria-hidden={true}
                        data-flx="ui.base-avatar.custom-status-badge-content">
                        {custom_status_badge}
                    </span>
                </span>
            }
        } else if !is_mobile_online {
            status_shape(status_color.clone(), &format!("flx-mask-presence-{shown_status}"))
        } else if AVATAR_SIZES.contains(&size) {
            status_shape(status_color.clone(), &format!("flx-mask-presence-online-mobile-{size}"))
        } else {
            status_shape(status_color.clone(), "flx-mask-presence-online-mobile")
        };
        let class = cx![
            styles::statusContainer,
            (is_typing || disable_status_tooltip, styles::statusTooltipDisabled),
            (reduced_motion, styles::reducedMotion),
        ];
        let place = style! {
            "--avatar-status-width" => rem_from_px(status_box.width),
            "--avatar-status-height" => rem_from_px(status_box.height),
            "--avatar-status-right" => rem_from_px(status_box.right),
            "--avatar-status-bottom" => rem_from_px(status_box.bottom),
            "--avatar-status-radius" => rem_from_px(status_box.radius),
            "--avatar-status-color" => status_color,
            "--avatar-typing-dot-gap" => rem_from_px(round(layout.inner_typing_height * TYPING_DOT_GAP_RATIO)),
            "--avatar-typing-dot-size" => rem_from_px(round(layout.inner_typing_height * TYPING_DOT_SIZE_RATIO)),
        };
        let badge = jsx! {
            <div className={class} style={place} role="img" aria-label={label} data-flx="ui.base-avatar.status-container">
                {content}
            </div>
        };
        match tooltip.filter(|_| !disable_status_tooltip) {
            Some(text) => jsx! { <Tooltip text={text} data-flx="ui.base-avatar.tooltip">{badge}</Tooltip> },
            None => badge,
        }
    });

    let user_tag = user_tag.filter(|tag| !tag.is_empty());
    let aria_label = is_clickable.then(|| match (status_label.filter(|label| !label.is_empty()), user_tag) {
        (Some(status), Some(tag)) => format!("{tag}, {status}").into(),
        (_, tag) => tag.unwrap_or_else(|| tr!("Avatar")),
    });
    jsx! {
        <div
            className={cx![styles::container, (is_clickable, styles::clickable), class_name]}
            style={style! { "width" => rem_from_px(size), "height" => rem_from_px(size), "flex-shrink" => 0 }}
            data-flx="ui.base-avatar.div"
            role={is_clickable.then_some("img")}
            aria-label={aria_label}
            aria-hidden={(!is_clickable).then_some(true)}
            {..rest}
        >
            <svg viewBox={format!("0 0 {size} {size}")} className={styles::overlay} aria-hidden={true} role="presentation"
                data-flx="ui.base-avatar.overlay">
                {dynamic_kind.map(|kind| jsx! {
                    <DynamicAvatarMask id={mask_id.clone()} kind={kind} size={size} layout={layout} statusBox={status_box}
                        animateShape={animates_mask && !shows_badge} reducedMotion={reduced_motion} />
                })}
                {has_placeholder.then(|| jsx! {
                    <rect
                        className={cx![
                            styles::placeholder,
                            if painted.is_none() { styles::placeholderVisible } else { styles::placeholderHidden },
                        ]}
                        style={painted.as_ref().is_some_and(|painted| painted.at_once).then(|| style! { "transition" => "none" })}
                        x={0} y={0} width={size} height={size} mask={mask_url.clone()} data-flx="ui.base-avatar.skeleton"
                    />
                })}
                {(!candidate_url.is_empty() && !failed).then(|| jsx! {
                    <foreignObject x={0} y={0} width={size} height={size} mask={mask_url.clone()}
                        data-flx="ui.base-avatar.image-frame">
                        <img
                            ref={image_ref}
                            className={styles::image}
                            src={candidate_url}
                            alt=""
                            aria-hidden={true}
                            draggable={false}
                            onLoad={image_loaded}
                            onError={report_error}
                            data-flx="ui.base-avatar.image"
                        />
                    </foreignObject>
                })}
                <rect className={styles::hoverOverlay} x={0} y={0} width={size} height={size} fill="black" mask={mask_url}
                    data-flx="ui.base-avatar.hover-overlay" />
            </svg>
            {badge}
        </div>
    }
}

/// `StatusIndicatorSvg`; fills what it stands in.
fn status_shape(color: Str, mask_id: &str) -> Node {
    jsx! {
        <svg
            width="100%"
            height="100%"
            style={style! { "display" => "block", "width" => "100%", "height" => "100%" }}
            viewBox="0 0 1 1"
            preserveAspectRatio="none"
            aria-hidden={true}
            data-flx="ui.base-avatar.status-indicator-svg.svg"
        >
            <rect x={0} y={0} width={1} height={1} fill={color} mask={format!("url(#{mask_id})")}
                data-flx="ui.base-avatar.status-indicator-svg.rect" />
        </svg>
    }
}
