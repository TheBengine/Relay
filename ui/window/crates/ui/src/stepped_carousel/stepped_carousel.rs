// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/stepped_carousel/SteppedCarousel.tsx and SteppedCarouselStateMachine.ts

use css::SteppedCarousel as styles;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, AnimatePresence, Ease, PresenceMode, Transition};
use ui_base::target;
use view::prelude::*;
use web::FocusOptions;

const SLIDE_DISTANCE_PX: f64 = 24.0;
const FOCUSABLE_SELECTOR: &str = "[data-step-focus=\"true\"],input:not([type=\"hidden\"]):not([disabled]):not([tabindex=\"-1\"]),button:not([disabled]):not([tabindex=\"-1\"]),a[href]:not([tabindex=\"-1\"]),select:not([disabled]):not([tabindex=\"-1\"]),textarea:not([disabled]):not([tabindex=\"-1\"]),[tabindex]:not([tabindex=\"-1\"])";

fn slide_offset(direction: i32) -> f64 {
    f64::from(direction.signum()) * SLIDE_DISTANCE_PX
}

#[derive(Clone, PartialEq)]
struct Shown {
    step: Str,
    steps: Vec<Str>,
    direction: i32,
    focus_on_step_change: bool,
    focus_request: u32,
}

impl Shown {
    /// The same with what the parent says now.
    fn told(&self, step: Str, steps: Vec<Str>, direction: Option<i32>, focus_on_step_change: bool) -> Self {
        let place = |of: &Str| steps.iter().position(|step| step == of).map(|at| at as i32);
        let way = match (place(&step), place(&self.step)) {
            (Some(now), Some(before)) => now - before,
            _ => 0,
        };
        let asks = focus_on_step_change && (self.step != step || !self.focus_on_step_change);
        Self {
            direction: direction.unwrap_or(if step == self.step { self.direction } else { way }),
            focus_request: self.focus_request + u32::from(asks),
            step,
            steps,
            focus_on_step_change,
        }
    }
}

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
    let still = accessibility().use_reduced_motion();
    let shown = use_ref(|| Shown {
        step: step.clone(),
        steps: steps.clone(),
        direction: direction.unwrap_or(0),
        focus_on_step_change,
        focus_request: 0,
    });
    shown.update(|shown| {
        let turned = direction.is_some_and(|direction| direction != shown.direction);
        if shown.step != step || shown.focus_on_step_change != focus_on_step_change || turned || shown.steps != steps {
            *shown = shown.told(step.clone(), steps, direction, focus_on_step_change);
        }
    });
    let model = shown.get();
    let height = use_state(|| None::<f64>);
    let pane = use_ref(|| None::<HtmlElement>);
    let focused = use_ref(|| 0u32);
    let request = model.focus_request;
    // The pane of a step that is still leaving is not this one.
    let place = use_callback((), move |node: Option<web::Element>| {
        if let Some(node) = node {
            pane.set(Some(node.unchecked_into()));
        }
    });
    use_layout_effect(model.step.clone(), with!((step) move || {
        let node = pane.get();
        if let Some(node) = &node {
            if request != focused.get() {
                focused.set(request);
                if !node.contains(dom::document().active_element().as_deref()) {
                    let first = node.query_selector(FOCUSABLE_SELECTOR).ok().flatten();
                    let options = FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = first.map_or(node.clone(), |first| first.unchecked_into()).focus_with_options(&options);
                }
            }
            if let Some(told) = &on_step_shown {
                told.call(step);
            }
        }
        node.map(|node| {
            let watched = node.clone();
            ResizeWatch::new(&[&watched], move |_| {
                let measured = f64::from(node.offset_height().max(node.scroll_height()));
                height.set((measured > 0.0).then_some(measured));
            })
        })
    }));
    let offset = if still { 0.0 } else { slide_offset(model.direction) };
    let away = Transition::tween(0.08).ease(Ease::EaseIn);
    let height = match height.get() {
        Some(height) => target! { "height" => height },
        None => target! { "height" => "auto" },
    };
    let named = aria_label.is_some();
    jsx! {
        <motion::Div
            className={styles::container}
            animate={height}
            transition={if still { Transition::none() } else { Transition::spring(460.0, 40.0).mass(0.7) }}
            aria-label={aria_label}
            role={named.then_some("group")}
            data-flx="ui.stepped-carousel.container"
            {..rest}
        >
            <AnimatePresence mode={PresenceMode::Wait} initial={false}>
                <motion::Div
                    key={model.step.clone()}
                    ref={place}
                    className={styles::pane}
                    initial={target! { "opacity" => 0, "x" => offset }}
                    animate={target! { "opacity" => 1, "x" => 0 }}
                    exit={target! { "opacity" => 0, "x" => -offset }.with_transition(if still { Transition::none() } else { away })}
                    transition={if still { Transition::none() } else { Transition::spring(520.0, 42.0).mass(0.7) }}
                    tabIndex={focus_on_step_change.then_some(-1)}
                    data-flx="ui.stepped-carousel.pane"
                >
                    {children}
                </motion::Div>
            </AnimatePresence>
        </motion::Div>
    }
}

#[component]
pub fn SteppedCarouselActions(children: Node, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! {
        <flx-ui-stepped-carousel-actions className={cx!["flx-element", styles::actions, class_name]} data-flx="ui.stepped-carousel.actions" {..rest}>
            {children}
        </flx-ui-stepped-carousel-actions>
    }
}
