// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderTooltipPortal.tsx and useSliderTooltip.ts

use css::SliderTooltip as styles;
use ui_base::accessibility::accessibility;
use ui_base::floating::{
    arrow, auto_update, compute_position, flip, offset, shift, AutoUpdate, FloatingPortal, Overflow, Placement, Reference,
    Strategy,
};
use ui_base::motion::{self, AnimatePresence, PresenceMode};
use ui_base::tooltip::{fullscreen_overflow_boundary, use_tooltip_portal_root};
use ui_base::utils::app_zoom::app_zoom_css_px;
use ui_base::utils::later;
use ui_base::utils::reduced_motion_animation::{reduced_motion_props, tooltip_motion};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Default)]
struct Placed {
    x: f64,
    y: f64,
    arrow_x: f64,
    is_ready: bool,
}

/// The value above the thumb while it is held, hovered or moved with the keys.
#[component]
pub fn SliderTooltipPortal(
    show_tooltip: bool,
    should_render: bool,
    value: f64,
    on_value_render: Option<Callback<f64, Node>>,
    thumb: Ref<Option<HtmlElement>>,
    /// Where it is put; else where all tooltips are.
    portal_root: Option<HtmlElement>,
) -> Node {
    let tooltip = use_ref(|| None::<HtmlElement>);
    let arrow_node = use_ref(|| None::<HtmlElement>);
    let frame = use_ref(|| None::<Frame>);
    let placed = use_state(Placed::default);
    let document = thumb.get().and_then(|thumb| thumb.owner_document()).unwrap_or_else(dom::document);
    let root = use_tooltip_portal_root(show_tooltip && portal_root.is_none(), &document);
    let root = portal_root.or(root);
    let is_elsewhere = root.as_ref().is_some_and(|root| root.owner_document() != Some(dom::document()));
    let moves = reduced_motion_props(tooltip_motion(), accessibility().use_reduced_motion() || is_elsewhere);

    let place_now = move || {
        let (Some(target), Some(tooltip)) = (thumb.get(), tooltip.get()) else { return };
        let css = tooltip.style();
        for (name, value) in [("position", "fixed"), ("left", "-9999px"), ("top", "-9999px")] {
            let _ = css.set_property(name, value);
        }
        let boundary = fullscreen_overflow_boundary(&target);
        let within = |padding: f64| {
            let overflow = Overflow::padding(padding);
            match &boundary {
                Some(boundary) => overflow.within(boundary),
                None => overflow,
            }
        };
        let mut middleware = vec![offset(8.0), flip(within(0.0)), shift(within(8.0))];
        middleware.extend(arrow_node.get().map(arrow));
        let at = compute_position(&Reference::from(&target), &tooltip, Placement::TOP, Strategy::Fixed, &middleware);
        let arrow_x = at.data.arrow.and_then(|arrow| arrow.x).unwrap_or(0.0);
        placed.set(Placed { x: at.x, y: at.y, arrow_x, is_ready: true });
        let _ = css.set_property("left", &app_zoom_css_px(at.x));
        let _ = css.set_property("top", &app_zoom_css_px(at.y));
    };
    let place = move || {
        if frame.with(Option::is_none) {
            frame.set(Some(Frame::next(move |_| {
                later(frame.take());
                place_now();
            })));
        }
    };
    // As in the source, the node of the last time is kept: only from the second time on is the thumb watched.
    let keep = use_callback((), move |node: Option<web::Element>| {
        if let Some(node) = node.and_then(|node| node.dyn_into().ok()) {
            tooltip.set(Some(node));
            place();
        }
    });
    use_layout_effect(show_tooltip, move || {
        let (thumb, last) = (thumb.get().filter(|_| show_tooltip)?, tooltip.get()?);
        place();
        let updating = auto_update(&Reference::from(&thumb), Some(&last), AutoUpdate::default(), place);
        Some(move || {
            drop(updating);
            later(frame.take());
        })
    });
    use_effect(show_tooltip, move || {
        if !show_tooltip {
            later(frame.take());
            placed.update(|placed| placed.is_ready = false);
        }
    });
    use_effect((value.to_bits(), show_tooltip), move || {
        if show_tooltip {
            place();
        }
    });
    use_effect((), move || move || later(frame.take()));

    let Some(render) = on_value_render.filter(|_| show_tooltip && should_render) else { return Node::Empty };
    let placed = placed.get();
    let at_arrow = || style! { "left" => app_zoom_css_px(placed.arrow_x), "margin-left" => "0" };
    jsx! {
        <FloatingPortal root={root}>
            <AnimatePresence mode={PresenceMode::Wait}>
                <motion::Div
                    key="slider-tooltip"
                    ref={keep}
                    style={style! {
                        "position" => "fixed",
                        "left" => app_zoom_css_px(placed.x),
                        "top" => app_zoom_css_px(placed.y),
                        "z-index" => "var(--z-index-tooltip)",
                        "visibility" => if placed.is_ready { "visible" } else { "hidden" },
                    }}
                    data-flx="ui.slider.slider-tooltip-portal.div"
                    initial={moves.initial} animate={moves.animate} exit={moves.exit} transition={moves.transition}
                >
                    <div className={styles::tooltip} data-flx="ui.slider.slider-tooltip-portal.div--2">
                        <div ref={arrow_node} className={cx![styles::tooltipPointer, styles::tooltipPointerBg]} style={at_arrow()}
                            data-flx="ui.slider.slider-tooltip-portal.div--3" />
                        <div className={styles::tooltipPointer} style={at_arrow()} data-flx="ui.slider.slider-tooltip-portal.div--4" />
                        <div className={styles::tooltipContent} data-flx="ui.slider.slider-tooltip-portal.div--5">{render.call(value)}</div>
                    </div>
                </motion::Div>
            </AnimatePresence>
        </FloatingPortal>
    }
}
