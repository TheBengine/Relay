// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/MediaModal.tsx and media_modal/shared.ts

use super::media_controls::{MediaActions, MediaOverlayActions, ZoomActions};
use super::media_rotation_math as rotation_math;
use super::pan_zoom_surface::{use_pan_zoom, PanZoomSurface};
use super::thumbnails::{MediaThumbnail, Thumbnails};
use crate::media::hooks::is_activation;
use crate::media::media_viewer::media_viewer;
use base::tr;
use css::{DirectionalIcons as directional, MediaModal as styles};
use icons::{CaretLeftIcon, CaretRightIcon, Icon, IconRef, Weight};
use std::rc::Rc;
use state::user::locale_utils::get_formatting_locale;
use ui::accessibility::accessibility;
use ui::state::overlay_stack::overlay_stack;
use ui::state::{layer_manager, LayerType};
use ui::theme::rem_from_px;
use ui::utils::modal_utils::modal_focus_inside_elements;
use ui::utils::percentage_formatting::format_rounded_percentage;
use ui::{FocusRing, Tooltip, TooltipPosition};
use ui_base::floating::{use_floating, FloatingFocusManager, FloatingOptions, InitialFocus, ReturnFocus};
use ui_base::{motion::{self, Transition}, target};
use view::prelude::*;
use web::{HtmlButtonElement, HtmlElement};

const BOTTOM_HUD_GAP_PX: f64 = 12.0;
const SIDE_BUTTON_INSET: f64 = 8.0 + 48.0 + 8.0;
const LEAST_CAROUSEL_HEIGHT: f64 = 54.0;
const LEAST_BOTTOM_HEIGHT: f64 = 44.0;

fn viewport_padding() -> f64 {
    let window = dom::window();
    let side = |size: Result<JsValue, JsValue>| size.ok().and_then(|size| size.as_f64()).unwrap_or_default();
    (side(window.inner_width()).min(side(window.inner_height())) * 0.05).clamp(16.0, 64.0).round()
}

/// How high the buttons above and below are, and whether those below stand over each other.
#[derive(Clone, Copy, Default, PartialEq)]
struct Overlays {
    top: f64,
    bottom: f64,
    is_stacked: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Bars {
    carousel: Ref<Option<HtmlElement>>,
    actions: Ref<Option<HtmlElement>>,
    info: Ref<Option<HtmlElement>>,
}
impl Bars {
    fn all(self) -> [Ref<Option<HtmlElement>>; 3] {
        [self.carousel, self.actions, self.info]
    }
    fn measure(self) -> Overlays {
        let [carousel, actions, info] = self.all().map(|bar| bar.get().map(|bar| bar.get_bounding_client_rect()));
        let height = |rect: &Option<web::DomRect>| rect.as_ref().map_or(0.0, |rect| rect.height());
        let is_stacked = actions.as_ref().zip(info.as_ref()).is_some_and(|(actions, info)| {
            info.width() > 0.0 && actions.right() + BOTTOM_HUD_GAP_PX > info.left()
        });
        let (actions, info) = (height(&actions), height(&info));
        let bottom = if is_stacked { actions + BOTTOM_HUD_GAP_PX + info } else { actions.max(info) };
        Overlays { top: height(&carousel).ceil(), bottom: bottom.ceil(), is_stacked }
    }
}

fn is_typing_into(target: Option<web::EventTarget>) -> bool {
    let target = target.and_then(|target| target.dyn_into::<HtmlElement>().ok());
    target.is_some_and(|target| matches!(target.tag_name().as_str(), "INPUT" | "TEXTAREA") || target.is_content_editable())
}

#[component]
fn NavButton(is_next: bool, on_hover: Callback<bool>, on_click: Callback) -> Node {
    let (class_name, position, label, icon): (_, _, _, IconRef) = if is_next {
        (styles::floatingNavButtonRight, TooltipPosition::Left, tr!("Next attachment"), CaretRightIcon::ICON)
    } else {
        (styles::floatingNavButtonLeft, TooltipPosition::Right, tr!("Previous attachment"), CaretLeftIcon::ICON)
    };
    let flx = |first: &'static str, second: &'static str| if is_next { second } else { first };
    let (enter, leave) = (on_hover.clone(), on_hover);
    jsx! {
        <div
            className={class_name}
            onPointerEnter={move || enter.call(true)}
            onPointerLeave={move || leave.call(false)}
            data-flx={flx("messaging.media-modal.floating-nav-button-left", "messaging.media-modal.floating-nav-button-right")}
        >
            <Tooltip text={label.clone()} position={position}>
                <span data-flx={flx("messaging.media-modal.span", "messaging.media-modal.span--2")}>
                    <FocusRing offset={-2.0}>
                        <button type="button" className={styles::floatingNavButton} onClick={on_click} aria-label={label}
                            data-flx={flx("messaging.media-modal.floating-nav-button", "messaging.media-modal.floating-nav-button--2")}>
                            <Icon icon={icon} size={rem_from_px(24)} weight={Weight::Bold} className={directional::mirrored}
                                data-flx={flx("messaging.media-modal.caret-left-icon", "messaging.media-modal.caret-right-icon")} />
                        </button>
                    </FocusRing>
                </span>
            </Tooltip>
        </div>
    }
}

/// `info`: name, dimensions and size of the file.
#[component]
pub fn MediaModal(
    title: Str,
    info: Vec<Str>,
    actions: MediaActions,
    enable_pan_zoom: bool,
    current_index: usize,
    thumbnails: Rc<[MediaThumbnail]>,
    children: Node,
) -> Node {
    let count = thumbnails.len();
    let has_several = count > 1;
    let is_still = accessibility().use_reduced_motion();
    let layer = use_id();
    let control = use_pan_zoom();
    let rotation = use_state(|| 0_i32);
    let is_hud_hovered = use_state(|| false);
    let padding = use_state(viewport_padding);
    let overlays = use_state(Overlays::default);
    let bars = Bars { carousel: use_ref(|| None), actions: use_ref(|| None), info: use_ref(|| None) };
    let close_button = use_ref(|| None::<HtmlButtonElement>);
    let return_focus = use_ref(|| rx::untracked(|| media_viewer().opened()).and_then(|opened| opened.return_focus_target));
    let floating = use_floating(FloatingOptions { open: Some(true), ..FloatingOptions::default() });
    let close = use_callback((), |()| media_viewer().close());
    let on_hover = use_callback((), move |hovered: bool| is_hud_hovered.set(hovered));

    use_layout_effect(current_index, move || {
        control.forget_snapshot();
        rotation.set(0);
    });
    use_effect((), with!((close) move || {
        layer_manager().add_layer(LayerType::Modal, layer.clone(), Some(close), None);
        let above = overlay_stack().enable_above_overlay_base();
        let body = dom::document().body();
        let overflow = body.as_ref().map(|body| {
            let before = body.style().get_property_value("overflow").unwrap_or_default();
            let _ = body.style().set_property("overflow", "hidden");
            before
        });
        padding.set(viewport_padding());
        let resized = Listener::new(&dom::window(), "resize", move |_: web::Event| padding.set(viewport_padding()));
        move || {
            drop(resized);
            layer_manager().remove_layer(LayerType::Modal, &layer);
            above();
            if let Some((body, overflow)) = body.zip(overflow) {
                let _ = body.style().set_property("overflow", &overflow);
            }
        }
    }));
    let handle_key = use_latest(with!((close) move |event: web::KeyboardEvent| {
        if event.default_prevented() {
            return;
        }
        let key = event.key();
        if key == "Escape" {
            return close.run();
        }
        if !has_several || is_typing_into(event.target()) {
            return;
        }
        // Several presses may come before the next picture is drawn.
        let now = rx::untracked(|| media_viewer().current_index());
        match key.as_str() {
            "ArrowLeft" => media_viewer().navigate((now + count - 1) % count),
            "ArrowRight" => media_viewer().navigate((now + 1) % count),
            _ => return,
        }
        event.prevent_default();
    }));
    use_effect((), move || Listener::new(&dom::window(), "keydown", move |event: web::KeyboardEvent| handle_key.call(event)));
    use_layout_effect((has_several, current_index), move || {
        let measure = move || overlays.set(bars.measure());
        measure();
        let shown: Vec<HtmlElement> = bars.all().into_iter().filter_map(Ref::get).collect();
        let watched: Vec<&web::Element> = shown.iter().map(|bar| &**bar as &web::Element).collect();
        let watch = ResizeWatch::new(&watched, move |_| measure());
        let resized = Listener::new(&dom::window(), "resize", move |_: web::Event| measure());
        move || drop((watch, resized))
    });

    let zoom = control.snapshot();
    let turned = rotation.get();
    let measured = overlays.get();
    let around = padding.get();
    let least_top = if has_several { LEAST_CAROUSEL_HEIGHT } else { 0.0 };
    let side = if has_several { (SIDE_BUTTON_INSET - around).max(0.0) } else { 0.0 };
    let offset = |part: f64, least: f64, most: f64| px((around * part).clamp(least, most).round());
    let sizing = style! {
        "--media-content-padding" => px(around),
        "--media-hud-inline-offset" => offset(0.24, 10.0, 16.0),
        "--media-hud-top-offset" => offset(0.22, 10.0, 16.0),
        "--media-hud-bottom-offset" => offset(0.28, 12.0, 22.0),
        "--media-top-overlay-height" => px(measured.top.max(least_top)),
        "--media-bottom-overlay-height" => px(measured.bottom.max(LEAST_BOTTOM_HEIGHT)),
        "--media-overlay-gap" => "12px",
        "--media-side-overlay-width" => px(side),
    };
    let is_sideways = rotation_math::is_sideways(turned);
    let media = jsx! {
        <div
            className={styles::mediaContainer}
            style={style! { "--media-rotation" => format!("{turned}deg") }}
            data-rotation-swapped={is_sideways.then_some("true")}
            data-pan-zoom-measured-box="true"
            data-flx="messaging.media-modal.wrapped-children.media-container"
        >
            {children}
        </div>
    };
    let media = if enable_pan_zoom {
        jsx! { <PanZoomSurface control={control} resetKey={Some(current_index)} onBackdropTap={close.clone()}>{media}</PanZoomSurface> }
    } else {
        let handle_key = with!((close) move |e: KeyboardEvent| if is_activation(&e) {
            e.prevent_default();
            close.run();
        });
        jsx! {
            <div className={styles::nonZoomMediaContainer}>
                <div className={styles::nonZoomBackdrop} role="button" tabIndex={0} onClick={close.clone()} onKeyDown={handle_key}
                    aria-label={tr!("Close media viewer")} />
                <div className={styles::nonZoomContent}>
                    <div className={styles::nonZoomContentInner}>{media}</div>
                </div>
            </div>
        }
    };
    let zoom_actions = enable_pan_zoom.then(|| ZoomActions {
        on_reset: Callback::new(move |()| {
            control.reset();
            rotation.update(|degrees| *degrees = rotation_math::nearest_default(*degrees));
        }),
        on_zoom_in: Callback::new(move |()| control.zoom_in()),
        on_zoom_out: Callback::new(move |()| control.zoom_out()),
        on_rotate_cw: Callback::new(move |()| rotation.update(|degrees| *degrees += rotation_math::STEP)),
        on_rotate_ccw: Callback::new(move |()| rotation.update(|degrees| *degrees -= rotation_math::STEP)),
        can_reset: !zoom.is_default || !rotation_math::is_default(turned),
        can_zoom_in: zoom.can_zoom_in,
        can_zoom_out: zoom.can_zoom_out,
    });
    let hides_hud = enable_pan_zoom && !zoom.is_default && !is_hud_hovered.get();
    let percent = (zoom.scale * 100.0).round();
    let parts = info.into_iter().chain([format_rounded_percentage(&get_formatting_locale(), percent).into()]);
    let parts = parts.filter(|part| !part.is_empty()).enumerate().map(|(index, part)| jsx! {
        <span key={format!("{part}-{index}")} className={styles::bottomInfoItem} data-flx="messaging.media-modal.bottom-info-item">
            {part}
        </span>
    });
    let appear = Transition::tween(if is_still { 0.0 } else { 0.2 });
    let select = move |index: usize| media_viewer().navigate(index);
    let inner = jsx! {
        <div
            className={styles::modalContentInner}
            style={sizing}
            data-zoom-state={if control.is_zoomed() { "zoomed" } else { "fit" }}
            data-media-hud-hidden={hides_hud.then_some("true")}
            data-media-hud-stacked={measured.is_stacked.then_some("true")}
            data-flx="messaging.media-modal.modal-content-inner"
        >
            <div className={styles::mediaArea} data-flx="messaging.media-modal.media-area">{media}</div>
            {has_several.then(|| jsx! {
                <>
                    <NavButton isNext={false} onHover={on_hover.clone()}
                        onClick={Callback::new(move |()| select((current_index + count - 1) % count))} />
                    <NavButton isNext={true} onHover={on_hover.clone()}
                        onClick={Callback::new(move |()| select((current_index + 1) % count))} />
                </>
            })}
            {has_several.then(|| jsx! {
                <Thumbnails thumbnails={thumbnails} currentIndex={current_index} onSelect={Callback::new(select)}
                    onHover={on_hover.clone()} rootRef={bars.carousel} />
            })}
            <MediaOverlayActions actions={actions} zoom={zoom_actions} onClose={close.clone()} onHover={on_hover.clone()}
                rootRef={bars.actions} closeButtonRef={close_button} />
            <div
                ref={bars.info}
                className={styles::bottomInfoBar}
                onPointerEnter={move || is_hud_hovered.set(true)}
                onPointerLeave={move || is_hud_hovered.set(false)}
                data-flx="messaging.media-modal.bottom-info-bar"
            >
                {parts.collect::<Vec<_>>()}
            </div>
        </div>
    };
    jsx! {
        <div className={styles::modalOverlay} role="dialog" aria-modal="true" aria-label={title} data-flx="messaging.media-modal.modal-overlay">
            <motion::Div
                className={styles::modalBackdrop}
                initial={target! { "opacity" => 0 }}
                animate={target! { "opacity" => 1 }}
                transition={appear.clone()}
                aria-hidden="true"
                onClick={close.clone()}
                data-flx="messaging.media-modal.modal-backdrop.close"
            />
            <FloatingFocusManager
                context={floating.clone()}
                initialFocus={InitialFocus::from(close_button)}
                returnFocus={ReturnFocus::from(return_focus)}
                outsideElementsInert
                getInsideElements={move || modal_focus_inside_elements(&dom::document())}
            >
                <motion::Div
                    ref={&floating.set_floating}
                    className={styles::modalContent}
                    initial={target! { "opacity" => 0 }}
                    animate={target! { "opacity" => 1 }}
                    transition={appear}
                    role="group"
                    tabIndex={-1}
                    data-flx="messaging.media-modal.modal-content"
                >
                    {inner}
                </motion::Div>
            </FloatingFocusManager>
        </div>
    }
}
