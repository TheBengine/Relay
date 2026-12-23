// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/stepped_carousel/SteppedCarousel.tsx

use super::stepped_carousel_state_machine::{resolve_height, Event, Given, Height, Snapshot};
use css::SteppedCarousel as styles;
use ui_base::motion::{self, AnimatePresence, Ease, PresenceMode, Target, Transition, Val, Variants};
use ui_base::target;
use view::prelude::*;

const SLIDE_DISTANCE_PX: f64 = 24.0;
const FOCUSABLE: &str = "[data-step-focus=\"true\"],\
    input:not([type=\"hidden\"]):not([disabled]):not([tabindex=\"-1\"]),\
    button:not([disabled]):not([tabindex=\"-1\"]),\
    a[href]:not([tabindex=\"-1\"]),\
    select:not([disabled]):not([tabindex=\"-1\"]),\
    textarea:not([disabled]):not([tabindex=\"-1\"]),\
    [tabindex]:not([tabindex=\"-1\"])";

fn prefers_reduced_motion() -> bool {
    let query = dom::window().match_media("(prefers-reduced-motion)").ok().flatten();
    query.is_some_and(|query| query.matches())
}

fn is_right_to_left() -> bool {
    dom::document().document_element().and_then(|html| html.get_attribute("dir")).as_deref() == Some("rtl")
}

fn away(direction: f64) -> Target {
    let x = if direction == 0.0 { 0.0 } else { direction.signum() * SLIDE_DISTANCE_PX };
    target! { "opacity" => 0, "x" => x }
}

fn slide_variants(reduced_motion: bool) -> Variants {
    let center = target! { "opacity" => 1, "x" => 0 };
    if reduced_motion {
        return Variants::new([("enter", away(0.0)), ("center", center), ("exit", away(0.0))]);
    }
    let leaves = Transition::tween(0.08).ease(Ease::EaseIn);
    Variants::new([("center", center.with_transition(Transition::spring(520.0, 42.0).mass(0.7)))])
        .with("enter", away)
        .with("exit", move |direction| away(-direction).with_transition(leaves.clone()))
}

/// Meeting a request for focus and measuring belong to the pane that is there, so each step is a pane of its own.
#[component]
fn Pane(
    step: Str,
    slide_direction: f64,
    reduced_motion: bool,
    focus_on_step_change: bool,
    /// The last request for focus, and the last one that was met.
    focus_request: Ref<(u32, u32)>,
    on_step_shown: Callback<Str>,
    on_measure: Callback<HtmlElement>,
    children: Node,
) -> Node {
    let pane = use_ref(|| None::<HtmlElement>);
    use_layout_effect((), move || {
        let element = pane.get()?;
        let (asked, met) = focus_request.get();
        if asked != met {
            focus_request.set((asked, asked));
            if !element.contains(dom::document().active_element().as_deref()) {
                let inside = element.query_selector(FOCUSABLE).ok().flatten();
                let target = inside.and_then(|inside| inside.dyn_into().ok()).unwrap_or_else(|| element.clone());
                let options = web::FocusOptions::new();
                options.set_prevent_scroll(true);
                let _ = target.focus_with_options(&options);
            }
        }
        on_step_shown.call(step);
        let watched = element.clone();
        Some(ResizeWatch::new(&[&watched], move |_| on_measure.call(element.clone())))
    });
    let variants = use_memo(reduced_motion, || slide_variants(reduced_motion));
    jsx! {
        <motion::Div
            ref={pane}
            className={styles::pane}
            custom={slide_direction}
            variants={variants}
            initial="enter"
            animate="center"
            exit="exit"
            transition={reduced_motion.then(Transition::none)}
            tabIndex={focus_on_step_change.then_some(-1)}
            data-flx="ui.stepped-carousel.pane"
        >
            {children}
        </motion::Div>
    }
}

/// Shows one step of several; the next one slides in from the side it lies on, and the height follows.
#[component]
pub fn SteppedCarousel(
    step: Str,
    steps: Vec<Str>,
    children: Node,
    direction: Option<i32>,
    focus_on_step_change: bool,
    on_step_shown: Option<Callback<Str>>,
    aria_label: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let reduced_motion = use_memo((), prefers_reduced_motion);
    let given = Given { step, steps, direction, focus_on_step_change };
    let snapshot = use_state(with!((given) move || Snapshot::new(given)));
    let mut shown = snapshot.get();
    if shown.differs_from(&given) {
        shown = shown.after(Event::PropsChanged(given));
        snapshot.set(shown.clone());
    }
    let slide_direction = f64::from(if is_right_to_left() { -shown.direction } else { shown.direction });
    let focus_request = use_ref(|| (0, 0));
    focus_request.update(|request| request.0 = shown.focus_request_id);
    let tell = use_latest(move |step: Str| {
        if let Some(on_step_shown) = &on_step_shown {
            on_step_shown.call(step);
        }
    });
    let measure = use_latest(move |pane: HtmlElement| {
        let (offset_height, scroll_height) = (pane.offset_height(), pane.scroll_height());
        let now = untracked(|| snapshot.get());
        if now.content_height != resolve_height(offset_height, scroll_height) {
            snapshot.set(now.after(Event::Measured { offset_height, scroll_height }));
        }
    });
    let height = match shown.content_height {
        Height::Auto => Val::from("auto"),
        Height::Px(height) => Val::from(height),
    };
    let transition = if reduced_motion { Transition::none() } else { Transition::spring(460.0, 40.0).mass(0.7) };
    let named = aria_label.as_ref().is_some_and(|label| !label.is_empty());
    jsx! {
        <motion::Div
            className={styles::container}
            animate={target! { "height" => height }}
            transition={transition}
            aria-label={aria_label}
            role={named.then_some("group")}
            data-flx="ui.stepped-carousel.container"
            {..rest}
        >
            <AnimatePresence mode={PresenceMode::Wait} initial={false} custom={slide_direction} data-flx="ui.stepped-carousel.stepped-carousel.animate-presence">
                <Pane
                    key={&shown.step}
                    step={shown.step.clone()}
                    slide_direction={slide_direction}
                    reduced_motion={reduced_motion}
                    focus_on_step_change={focus_on_step_change}
                    focus_request={focus_request}
                    on_step_shown={tell}
                    on_measure={measure}
                >
                    {children}
                </Pane>
            </AnimatePresence>
        </motion::Div>
    }
}

/// The buttons under a step.
#[component]
pub fn SteppedCarouselActions(children: Node, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    let attrs = Attrs::new()
        .set("class", cx!["flx-element", styles::actions, class_name])
        .set("data-flx", "ui.stepped-carousel.actions")
        .merge(rest);
    Node::element("flx-ui-stepped-carousel-actions", None, attrs, vec![children])
}
