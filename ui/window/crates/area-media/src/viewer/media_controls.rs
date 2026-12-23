// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/media_modal/MediaControls.tsx

use base::tr;
use css::{DirectionalIcons as directional, MediaModal as styles};
use icons::*;
use ui::theme::rem_from_px;
use ui::{FocusRing, Tooltip, TooltipPosition};
use view::prelude::*;
use web::{HtmlButtonElement, HtmlElement};

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Default,
    /// Something that is switched on.
    PrimaryActive,
    Danger,
}

#[component]
fn OverlayTooltipButton(
    icon: IconRef,
    #[default(Weight::Bold)] weight: Weight,
    icon_flx: &'static str,
    icon_class: Option<&'static str>,
    label: Str,
    #[default(Look::Default)] look: Look,
    disabled: bool,
    on_click: Option<Callback>,
    button_ref: Option<Ref<Option<HtmlButtonElement>>>,
) -> Node {
    let active = look == Look::PrimaryActive;
    let look = match look {
        Look::Default => styles::controlButtonDefault,
        Look::PrimaryActive => styles::controlButtonPrimaryActive,
        Look::Danger => styles::controlButtonDanger,
    };
    let own = use_ref(|| None);
    let class_name = cx![styles::controlButton, look, (disabled, styles::controlButtonDisabled)];
    jsx! {
        <Tooltip text={label.clone()} position={TooltipPosition::Top} data-flx="messaging.media-modal.overlay-tooltip-button.tooltip">
            <span className={styles::overlayActionButtonWrap} data-flx="messaging.media-modal.overlay-tooltip-button.wrap">
                <FocusRing offset={-2.0} enabled={!disabled}>
                    <button
                        ref={button_ref.unwrap_or(own)}
                        type="button"
                        onClick={move || {
                            if let Some(on_click) = on_click.as_ref().filter(|_| !disabled) {
                                on_click.run();
                            }
                        }}
                        className={class_name}
                        aria-label={label}
                        aria-pressed={active.then_some("true")}
                        disabled={disabled}
                        data-flx="messaging.media-modal.control-button"
                    >
                        <Icon icon={icon} size={rem_from_px(20)} weight={weight} className={icon_class.map(Str::from)} data-flx={icon_flx} />
                    </button>
                </FocusRing>
            </span>
        </Tooltip>
    }
}

/// What can be done with the picture shown; what is `None` has no button.
#[derive(Clone, Default, PartialEq)]
pub struct MediaActions {
    pub is_favorited: bool,
    pub on_favorite: Option<Callback>,
    pub on_download: Option<Callback>,
    pub on_open_in_browser: Option<Callback>,
    pub on_copy_link: Option<Callback>,
    pub on_copy_media: Option<Callback>,
    pub on_reply: Option<Callback>,
    pub on_forward: Option<Callback>,
    pub on_view_post: Option<Callback>,
}

/// `None` where the picture cannot be zoomed.
#[derive(Clone, PartialEq)]
pub struct ZoomActions {
    pub on_reset: Callback,
    pub on_zoom_in: Callback,
    pub on_zoom_out: Callback,
    pub on_rotate_cw: Callback,
    pub on_rotate_ccw: Callback,
    pub can_reset: bool,
    pub can_zoom_in: bool,
    pub can_zoom_out: bool,
}

fn button(icon: IconRef, icon_flx: &'static str, label: Str, on_click: Option<Callback>) -> Node {
    if on_click.is_none() {
        return Node::Empty;
    }
    let points = icon == ArrowBendUpLeftIcon::ICON || icon == ArrowBendUpRightIcon::ICON;
    let icon_class = points.then_some(directional::mirrored);
    jsx! { <OverlayTooltipButton icon={icon} iconFlx={icon_flx} iconClass={icon_class} label={label} onClick={on_click} /> }
}

#[component]
pub fn MediaOverlayActions(
    actions: MediaActions,
    zoom: Option<ZoomActions>,
    on_close: Callback,
    on_hover: Callback<bool>,
    root_ref: Ref<Option<HtmlElement>>,
    close_button_ref: Ref<Option<HtmlButtonElement>>,
) -> Node {
    let gap = |flx: &'static str| jsx! { <div className={styles::overlayActionGap} aria-hidden="true" data-flx={flx} /> };
    let has_message_actions = actions.on_view_post.is_some() || actions.on_reply.is_some() || actions.on_forward.is_some();
    let favorite = actions.on_favorite.map(|on_favorite| {
        let (weight, look, label) = if actions.is_favorited {
            (Weight::Fill, Look::PrimaryActive, tr!("Remove from favorites"))
        } else {
            (Weight::Bold, Look::Default, tr!("Add to favorites"))
        };
        jsx! {
            <OverlayTooltipButton icon={StarIcon::ICON} weight={weight} look={look} label={label} onClick={Some(on_favorite)}
                iconFlx="messaging.media-modal.media-overlay-actions.favorite-icon" />
        }
    });
    let zoom_button = |icon: IconRef, flx: &'static str, label: Str, on_click: fn(&ZoomActions) -> &Callback, can: fn(&ZoomActions) -> bool| {
        let on_click = zoom.as_ref().map(|zoom| on_click(zoom).clone());
        jsx! {
            <OverlayTooltipButton icon={icon} iconFlx={flx} label={label} onClick={on_click}
                disabled={!zoom.as_ref().is_some_and(can)} />
        }
    };
    let (enter, leave) = (on_hover.clone(), on_hover);
    jsx! {
        <div
            ref={root_ref}
            className={styles::overlayActionBar}
            role="toolbar"
            aria-label={tr!("Media controls")}
            onPointerEnter={move || enter.call(true)}
            onPointerLeave={move || leave.call(false)}
            data-flx="messaging.media-modal.media-overlay-actions.action-bar"
        >
            <OverlayTooltipButton buttonRef={Some(close_button_ref)} icon={XIcon::ICON} look={Look::Danger} label={tr!("Close modal")}
                onClick={Some(on_close)} iconFlx="messaging.media-modal.media-overlay-actions.close-icon" />
            {gap("messaging.media-modal.media-controls.media-overlay-actions.overlay-action-gap")}
            {button(ArrowSquareOutIcon::ICON, "messaging.media-modal.media-overlay-actions.open-icon", tr!("Open in browser"),
                actions.on_open_in_browser)}
            {button(LinkIcon::ICON, "messaging.media-modal.media-overlay-actions.link-icon", tr!("Copy link"), actions.on_copy_link)}
            {button(CopySimpleIcon::ICON, "messaging.media-modal.media-overlay-actions.copy-icon", tr!("Copy media to clipboard"),
                actions.on_copy_media)}
            {favorite}
            {button(DownloadSimpleIcon::ICON, "messaging.media-modal.media-overlay-actions.download-icon", tr!("Download media"),
                actions.on_download)}
            {gap("messaging.media-modal.media-controls.media-overlay-actions.overlay-action-gap--2")}
            {zoom.is_some().then(|| jsx! {
                <>
                    {zoom_button(ArrowCounterClockwiseIcon::ICON, "messaging.media-modal.media-overlay-actions.rotate-ccw-icon",
                        tr!("Rotate counterclockwise"), |zoom| &zoom.on_rotate_ccw, |_| true)}
                    {zoom_button(ArrowClockwiseIcon::ICON, "messaging.media-modal.media-overlay-actions.rotate-cw-icon",
                        tr!("Rotate clockwise"), |zoom| &zoom.on_rotate_cw, |_| true)}
                </>
            })}
            {zoom_button(ArrowsInSimpleIcon::ICON, "messaging.media-modal.media-overlay-actions.reset-icon",
                tr!("Reset media position"), |zoom| &zoom.on_reset, |zoom| zoom.can_reset)}
            {zoom_button(MagnifyingGlassPlusIcon::ICON, "messaging.media-modal.media-overlay-actions.zoom-in-icon",
                tr!("Zoom in"), |zoom| &zoom.on_zoom_in, |zoom| zoom.can_zoom_in)}
            {zoom_button(MagnifyingGlassMinusIcon::ICON, "messaging.media-modal.media-overlay-actions.zoom-out-icon",
                tr!("Zoom out"), |zoom| &zoom.on_zoom_out, |zoom| zoom.can_zoom_out)}
            {has_message_actions.then(|| jsx! {
                <div className={styles::overlayActionLargeGap} aria-hidden="true"
                    data-flx="messaging.media-modal.media-controls.media-overlay-actions.overlay-action-large-gap" />
            })}
            {button(ChatCircleIcon::ICON, "messaging.media-modal.media-overlay-actions.view-post-icon", tr!("Open post"),
                actions.on_view_post)}
            {button(ArrowBendUpLeftIcon::ICON, "messaging.media-modal.media-overlay-actions.reply-icon", tr!("Reply to message"),
                actions.on_reply)}
            {button(ArrowBendUpRightIcon::ICON, "messaging.media-modal.media-overlay-actions.forward-icon", tr!("Forward media"),
                actions.on_forward)}
        </div>
    }
}
