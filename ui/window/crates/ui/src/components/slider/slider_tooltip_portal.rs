// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderTooltipPortal.tsx and useSliderTooltip.ts

use css::SliderTooltip as styles;
use ui_base::accessibility::accessibility;
use ui_base::floating::*;
use ui_base::motion::{self, AnimatePresence, PresenceMode};
use ui_base::tooltip::{fullscreen_overflow_boundary, use_tooltip_portal_root};
use ui_base::utils::app_zoom_css_px;
use ui_base::utils::reduced_motion_animation::{reduced_motion_props, tooltip_motion};
use view::prelude::*;

#[derive(Clone, Copy, Default, PartialEq)]
struct Placed {
    x: f64,
    y: f64,
    arrow_x: f64,
    is_ready: bool,
}

#[derive(Clone, Copy)]
struct Tip {
    thumb: Ref<Option<HtmlElement>>,
    tooltip: Ref<Option<HtmlElement>>,
    arrow: Ref<Option<HtmlElement>>,
    frame: Ref<Option<Frame>>,
    placed: State<Placed>,
}

impl Tip {
    fn place_now(self) {
        let (Some(thumb), Some(tooltip)) = (self.thumb.get(), self.tooltip.get()) else { return };
        let css = tooltip.style();
        for (name, value) in [("position", "fixed"), ("left", "-9999px"), ("top", "-9999px")] {
            let _ = css.set_property(name, value);
        }
        let boundary = fullscreen_overflow_boundary(&thumb);
        let within = |padding: f64| match &boundary {
            Some(boundary) => Overflow::padding(padding).within(boundary),
            None => Overflow::padding(padding),
        };
        let mut middleware = vec![offset(8), flip(within(0.0)), shift(within(8.0))];
        middleware.extend(self.arrow.get().map(arrow));
        let at = compute_position(&Reference::from(&thumb), &tooltip, Placement::TOP, Strategy::Fixed, &middleware);
        let _ = css.set_property("left", &app_zoom_css_px(at.x));
        let _ = css.set_property("top", &app_zoom_css_px(at.y));
        let arrow_x = at.data.arrow.and_then(|arrow| arrow.x).unwrap_or(0.0);
        self.placed.set(Placed { x: at.x, y: at.y, arrow_x, is_ready: true });
    }
    /// Once in a frame.
    fn place(self) {
        if self.frame.with(Option::is_none) {
            self.frame.set(Some(Frame::next(move |_| {
                // The frame that runs must not be dropped by itself.
                view::queue_microtask({
                    let done = self.frame.take();
                    move || drop(done)
                });
                self.place_now();
            })));
        }
    }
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
    let tip = Tip {
        thumb,
        tooltip: use_ref(|| None),
        arrow: use_ref(|| None),
        frame: use_ref(|| None),
        placed: use_state(Placed::default),
    };
    let global_root = use_tooltip_portal_root(show_tooltip && portal_root.is_none(), &dom::document());
    let root = portal_root.or(global_root);
    let moves = reduced_motion_props(tooltip_motion(), accessibility().use_reduced_motion());
    use_effect(show_tooltip, move || {
        if !show_tooltip {
            tip.frame.take();
            tip.placed.update(|placed| placed.is_ready = false);
        }
    });
    use_layout_effect(show_tooltip, move || {
        let elements = tip.thumb.get().zip(tip.tooltip.get()).filter(|_| show_tooltip);
        let watching = elements.map(|(thumb, tooltip)| {
            tip.place();
            thumb.is_connected().then(|| {
                auto_update(&Reference::from(&thumb), Some(&tooltip), AutoUpdate::default(), move || tip.place())
            })
        });
        Cleanup::new(move || {
            drop(watching);
            tip.frame.take();
        })
    });
    use_effect((value, show_tooltip), move || {
        if show_tooltip {
            tip.place();
        }
    });
    let set_tooltip = use_callback((), move |node: Option<web::Element>| {
        let is_there = node.is_some();
        tip.tooltip.set(node.map(JsCast::unchecked_into));
        if is_there {
            tip.place();
        }
    });
    let Some(render) = on_value_render.filter(|_| show_tooltip && should_render) else { return Node::Empty };
    let placed = tip.placed.get();
    let pointer = || style! { "left" => px(placed.arrow_x), "margin-left" => "0" };
    jsx! {
        <FloatingPortal root={root}>
            <AnimatePresence mode={PresenceMode::Wait}>
                <motion::Div
                    key="slider-tooltip"
                    ref={set_tooltip}
                    style={style! {
                        "position" => "fixed",
                        "left" => app_zoom_css_px(placed.x),
                        "top" => app_zoom_css_px(placed.y),
                        "z-index" => "var(--z-index-tooltip)",
                        "visibility" => if placed.is_ready { "visible" } else { "hidden" },
                    }}
                    data-flx="ui.slider.slider-tooltip-portal.div"
                    initial={moves.initial}
                    animate={moves.animate}
                    exit={moves.exit}
                    transition={moves.transition}
                >
                    <div className={styles::tooltip} data-flx="ui.slider.slider-tooltip-portal.div--2">
                        <div
                            ref={tip.arrow}
                            className={cx![styles::tooltipPointer, styles::tooltipPointerBg]}
                            style={pointer()}
                            data-flx="ui.slider.slider-tooltip-portal.div--3"
                        />
                        <div className={styles::tooltipPointer} style={pointer()} data-flx="ui.slider.slider-tooltip-portal.div--4" />
                        <div className={styles::tooltipContent} data-flx="ui.slider.slider-tooltip-portal.div--5">
                            {render.call(value)}
                        </div>
                    </div>
                </motion::Div>
            </AnimatePresence>
        </FloatingPortal>
    }
}
