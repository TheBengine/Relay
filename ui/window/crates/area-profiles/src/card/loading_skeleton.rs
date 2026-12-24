// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/profile/UserProfileLoadingSkeleton.tsx

use super::surface_geometry::{
    modal_banner_avatar_cutout, modal_geometry_style, popout_banner_avatar_cutout, popout_geometry_style,
};
use base::tr;
use css::UserProfileLoadingSkeleton as styles;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, Ease, Transition};
use ui_base::target;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const FLX: &str = "user.profile.user-profile-loading-skeleton";

#[component]
fn BannerMask(is_modal: bool, mask_id: Str) -> Node {
    let (cutout, part) = if is_modal {
        (modal_banner_avatar_cutout(), "modal-banner-mask")
    } else {
        (popout_banner_avatar_cutout(), "popout-banner-mask")
    };
    let flx = |name: &str| format!("{FLX}.{part}.{name}");
    jsx! {
        <svg className={styles::bannerMask} viewBox={cutout.view_box()} preserveAspectRatio="none" aria-hidden="true"
            data-flx={flx("banner-mask")}>
            <mask id={&mask_id} data-flx={flx("mask")}>
                <rect fill="white" x="0" y="0" width={cutout.width} height={cutout.height} data-flx={flx("rect")} />
                <circle fill="black" cx={cutout.cx()} cy={cutout.cy} r={cutout.r} data-flx={flx("circle")} />
            </mask>
            <foreignObject x="0" y="0" width={cutout.width} height={cutout.height} overflow="visible" mask={format!("url(#{mask_id})")}
                data-flx={flx("foreign-object")}>
                <div className={styles::bannerFill} data-flx={flx("banner-fill")} />
            </foreignObject>
        </svg>
    }
}

fn line(class_name: &'static str) -> Node {
    jsx! { <div className={cx![styles::line, class_name]} aria-hidden="true" data-flx={format!("{FLX}.skeleton-line.line")} /> }
}
/// A part that only stands for something: `part` is the end of its `data-flx`.
fn shape(class_name: Str, part: &str) -> Node {
    jsx! { <div className={class_name} aria-hidden="true" data-flx={format!("{FLX}.{part}")} /> }
}
fn section(part: &str, lines: &[&'static str]) -> Node {
    jsx! {
        <div className={styles::section} data-flx={format!("{FLX}.{part}")}>
            {line(styles::sectionTitle)}
            {lines.iter().map(|class_name| line(class_name)).collect::<Vec<_>>()}
        </div>
    }
}

const LONG: &[&str] = &[styles::sectionLineLong, styles::sectionLineMedium, styles::sectionLineShort];

fn popout_content() -> Node {
    let flx = |name: &str| format!("{FLX}.popout-skeleton-content.{name}");
    let pill = |width: Option<u32>, name: &str| jsx! {
        <div className={styles::pill} style={style! { "--profile-skeleton-pill-width" => width.map(rem_from_px) }} data-flx={flx(name)} />
    };
    let connection = |name: &str| jsx! { <div className={styles::connectionPill} data-flx={flx(name)} /> };
    jsx! {
        <>
            <div className={styles::content} data-flx={flx("content")}>
                {line(styles::nameLine)}
                {line(styles::usernameLine)}
                {line(styles::statusLine)}
                {shape(cx![styles::block, styles::activityBlock], "popout-skeleton-content.block")}
                {section("popout-skeleton-content.section", LONG)}
                {section("popout-skeleton-content.section--2", &LONG[1..])}
                <div className={styles::roleRow} aria-hidden="true" data-flx={flx("role-row")}>
                    {pill(None, "pill")}
                    {pill(Some(58), "pill--2")}
                    {pill(Some(72), "pill--3")}
                </div>
                <div className={styles::connectionRow} aria-hidden="true" data-flx={flx("connection-row")}>
                    {connection("connection-pill")}
                    {connection("connection-pill--2")}
                    {connection("connection-pill--3")}
                </div>
            </div>
            <div className={styles::footer} data-flx={flx("footer")}>
                {shape(styles::button.into(), "popout-skeleton-content.button")}
            </div>
        </>
    }
}

fn modal_content() -> Node {
    let flx = |name: &str| format!("{FLX}.modal-skeleton-content.{name}");
    let tab = |name: &str| jsx! { <div className={styles::tab} data-flx={flx(name)} /> };
    let mutual = |number: &str| jsx! {
        <div className={styles::mutualRow} data-flx={flx(&format!("mutual-row{number}"))}>
            {shape(styles::smallAvatar.into(), &format!("modal-skeleton-content.small-avatar{number}"))}
            <div className={styles::mutualText} data-flx={flx(&format!("mutual-text{number}"))}>
                {line(styles::sectionLineMedium)}
                {line(styles::sectionLineShort)}
            </div>
        </div>
    };
    jsx! {
        <div className={styles::content} data-flx={flx("content")}>
            <div className={styles::modalUserInfo} data-flx={flx("modal-user-info")}>
                {line(styles::modalNameLine)}
                {line(styles::modalTagLine)}
                {line(styles::statusLine)}
            </div>
            <div className={styles::tabs} aria-hidden="true" data-flx={flx("tabs")}>{tab("tab")}{tab("tab--2")}{tab("tab--3")}</div>
            <div className={styles::panel} data-flx={flx("panel")}>
                {shape(cx![styles::block, styles::activityBlock], "modal-skeleton-content.block")}
                {section("modal-skeleton-content.section", LONG)}
                {mutual("")}
                {mutual("--2")}
            </div>
        </div>
    }
}

/// Stands where the profile will be; `is_modal`: the window, else the small one.
#[component]
pub fn UserProfileLoadingSkeleton(is_modal: bool, border_color: Option<Str>) -> Node {
    let mask_id: Str = format!("profile_skeleton_{}", use_id().replace(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-', "")).into();
    let pulses = !accessibility().use_reduced_motion();
    let style = if is_modal { modal_geometry_style() } else { popout_geometry_style() };
    let style = match border_color {
        Some(color) => style.with("--profile-skeleton-border-color", color),
        None => style,
    };
    let animate = if pulses { target! { "opacity" => [1.0, 0.65, 1.0] } } else { target! {} };
    let transition = Transition::tween(1.4).ease(Ease::EaseInOut).repeat(f64::INFINITY);
    let of_modal = |part: fn() -> Node| if is_modal { part() } else { Node::Empty };
    jsx! {
        <div className={cx![styles::surface, if is_modal { styles::modal } else { styles::popout }]} style={style} role="status"
            aria-label={tr!("Loading profile")} data-flx={format!("{FLX}.surface")}>
            <motion::Div className={styles::pulse} animate={animate} transition={transition} data-flx={format!("{FLX}.pulse")}>
                <div className={styles::header} data-flx={format!("{FLX}.header")}>
                    <div className={styles::banner} data-flx={format!("{FLX}.banner")}>
                        <BannerMask isModal={is_modal} maskId={mask_id} />
                        {(!is_modal).then(|| shape(styles::popoutAvatarSlot.into(), "popout-avatar-slot"))}
                        {(!is_modal).then(|| shape(styles::popoutAvatarStatus.into(), "popout-avatar-status"))}
                    </div>
                    <div className={styles::headerLower} data-flx={format!("{FLX}.header-lower")}>
                        {of_modal(|| shape(styles::avatar.into(), "avatar"))}
                        {of_modal(|| jsx! {
                            <div className={styles::modalActions} aria-hidden="true" data-flx={format!("{FLX}.modal-actions")}>
                                <div className={styles::modalActionButton} data-flx={format!("{FLX}.modal-action-button")} />
                                <div className={styles::modalActionIcon} data-flx={format!("{FLX}.modal-action-icon")} />
                            </div>
                        })}
                    </div>
                </div>
                {if is_modal { modal_content() } else { popout_content() }}
            </motion::Div>
        </div>
    }
}
