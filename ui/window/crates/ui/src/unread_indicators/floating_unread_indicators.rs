// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FloatingUnreadIndicators.tsx

use super::floating_unread_edges::{
    FloatingUnreadEdges, FloatingUnreadTarget, FloatingUnreadTargetBounds, FloatingUnreadTargetIndex,
    MeasuredFloatingUnreadTarget, VerticalEdge,
};
use super::scroll_indicator_state_machine::ScrollIndicatorSeverity;
use crate::accessibility::accessibility;
use crate::hooks_shared::Shared;
use crate::motion::{self, AnimatePresence, Ease, Transition};
use crate::scroller::{Glide, ScrollerHandle};
use crate::utils::later;
use crate::utils::scroll_viewport_geometry::resolve_visible_scroll_viewport_height;
use css::FloatingUnreadIndicators as styles;
use rustc_hash::FxHashMap;
use ui_base::focus_ring::FocusRing;
use ui_base::target;
use view::prelude::*;
use view::web::{Element, HtmlElement};

const SCROLL_TARGET_PADDING_PX: f64 = 12.0;
const SETTLE_REFRESH_DELAY_MS: i32 = 280;

#[derive(Clone, Copy, PartialEq)]
enum RefreshScope {
    Geometry,
    Scroll,
    Targets,
}

type Bounds = FxHashMap<Str, FloatingUnreadTargetBounds>;
type GetTargetBounds = Callback<Vec<FloatingUnreadTarget>, Bounds>;

/// animejs' `out(3)` and `inOut(2)`.
const EASE_OUT_3: Ease = Ease::Bezier(0.215, 0.61, 0.355, 1.0);
const EASE_IN_OUT_2: Ease = Ease::Bezier(0.455, 0.03, 0.515, 0.955);

#[component]
fn FloatingUnreadPill(
    label: Str,
    severity: ScrollIndicatorSeverity,
    direction: VerticalEdge,
    on_click: Callback,
) -> Node {
    let direction_offset = if direction == VerticalEdge::Top { -10 } else { 10 };
    let severity_class_name = match severity {
        ScrollIndicatorSeverity::Mention => styles::indicatorMention,
        ScrollIndicatorSeverity::Unread => styles::indicatorBrand,
    };
    let shown = target! { "opacity" => 1, "y" => 0, "scale" => 1 };
    if accessibility().use_reduced_motion() {
        return jsx! {
            <FocusRing offset={-2.0} data-flx="app.floating-unread-indicators.floating-unread-pill.focus-ring">
                <motion::Button type="button" className={cx![styles::indicator, severity_class_name]} onClick={on_click}
                    initial={&shown} animate={&shown} exit={shown.clone().with_transition(Transition::none())}
                    transition={Transition::none().ease(EASE_OUT_3)} aria-label={&label}
                    data-flx="app.floating-unread-indicators.floating-unread-pill.indicator.click.button">
                    {&label}
                </motion::Button>
            </FocusRing>
        };
    }
    let hidden = target! { "opacity" => 0, "y" => direction_offset, "scale" => 0.96 };
    jsx! {
        <FocusRing offset={-2.0} data-flx="app.floating-unread-indicators.floating-unread-pill.focus-ring--2">
            <motion::Button type="button" className={cx![styles::indicator, severity_class_name]} onClick={on_click}
                initial={&hidden} animate={&shown}
                exit={hidden.clone().with_transition(Transition::tween(0.16).ease(EASE_IN_OUT_2))}
                transition={Transition::tween(0.18).ease(EASE_OUT_3)}
                whileHover={target! { "scale" => 1.05 }} whileTap={target! { "y" => 1 }} aria-label={&label}
                data-flx="app.floating-unread-indicators.floating-unread-pill.indicator.click.button--2">
                {&label}
            </motion::Button>
        </FocusRing>
    }
}

/// The children of the content, whose sizes move everything below them.
fn scroll_content_elements(container: &HtmlElement) -> Vec<Element> {
    let Some(wrapper) = container.first_element_child() else { return Vec::new() };
    let children = wrapper.children();
    if children.length() == 0 {
        return vec![wrapper];
    }
    (0..children.length()).filter_map(|index| children.item(index)).collect()
}

fn align_mounted_target(scroller: ScrollerHandle, target: &HtmlElement, direction: VerticalEdge, animate: bool) -> bool {
    let Some(container) = scroller.viewport() else { return false };
    let container_rect = container.get_bounding_client_rect();
    let target_rect = target.get_bounding_client_rect();
    let scroll_top = dom::scroll_top(&container);
    let to = match direction {
        VerticalEdge::Top => scroll_top + target_rect.top() - container_rect.top() - SCROLL_TARGET_PADDING_PX,
        VerticalEdge::Bottom => {
            scroll_top + target_rect.bottom() - container_rect.top() + SCROLL_TARGET_PADDING_PX
                - resolve_visible_scroll_viewport_height(&container)
        }
    };
    scroller.scroll_to(to, Glide::from(animate));
    true
}

/// The newest props, for timers and listeners of older renders.
#[derive(Clone)]
struct Given {
    targets: Shared<FloatingUnreadTarget>,
    get_target_node: Callback<Str, Option<HtmlElement>>,
    get_target_bounds: GetTargetBounds,
    scroll_to_target: Callback<(Str, VerticalEdge), bool>,
}

#[derive(Clone, Copy)]
struct Indicators {
    scroller: ScrollerHandle,
    given: Ref<Given>,
    edges: State<FloatingUnreadEdges>,
    measured: State<bool>,
    frame: Ref<Option<Frame>>,
    target_alignment_frame: Ref<Option<Frame>>,
    settle_timer: Ref<Option<Timer>>,
    geometry_settle_timer: Ref<Option<Timer>>,
    geometry_settle_armed: Ref<bool>,
    geometry_settle_suppressed: Ref<bool>,
    geometry_invalidated: Ref<bool>,
    target_index_invalidated: Ref<bool>,
    visible_viewport_height: Ref<f64>,
    target_bounds_cache: Ref<Bounds>,
    pending_scroll_top: Ref<Option<f64>>,
    target_index: Ref<FloatingUnreadTargetIndex>,
}

impl Indicators {
    fn refresh_target_index(self) {
        let targets = self.given.with(|given| given.targets.clone());
        let unmeasured: Vec<FloatingUnreadTarget> = self.target_bounds_cache.with(|cache| {
            targets.iter().filter(|target| !cache.contains_key(&target.id)).cloned().collect()
        });
        if !unmeasured.is_empty() {
            let measured = self.given.with(|given| given.get_target_bounds.clone()).call(unmeasured);
            self.target_bounds_cache.update(|cache| cache.extend(measured));
        }
        self.target_bounds_cache.update(|cache| {
            if cache.len() > targets.len() {
                cache.retain(|id, _| targets.iter().any(|target| target.id == *id));
            }
        });
        let index = self.target_bounds_cache.with(|cache| FloatingUnreadTargetIndex::from_bounds(&targets, cache));
        self.target_index.set(index);
    }

    fn show_nothing(self) {
        self.target_index.set(FloatingUnreadTargetIndex::default());
        self.edges.set(FloatingUnreadEdges::default());
    }

    fn refresh_now(self) {
        let Some(container) = self.scroller.viewport() else {
            self.pending_scroll_top.set(None);
            return self.show_nothing();
        };
        if self.given.with(|given| given.targets.is_empty()) {
            self.pending_scroll_top.set(None);
            self.target_bounds_cache.update(FxHashMap::clear);
            return self.show_nothing();
        }
        if self.geometry_invalidated.replace(false) {
            self.target_index_invalidated.set(true);
            self.target_bounds_cache.update(FxHashMap::clear);
            self.visible_viewport_height.set(resolve_visible_scroll_viewport_height(&container));
            if self.geometry_settle_suppressed.replace(false) {
                self.geometry_settle_armed.set(false);
            } else if !self.geometry_settle_armed.replace(true) {
                self.geometry_settle_timer.set(Some(Timer::after(SETTLE_REFRESH_DELAY_MS, move || {
                    later(self.geometry_settle_timer.take());
                    self.geometry_settle_armed.set(false);
                    self.geometry_settle_suppressed.set(true);
                    self.geometry_invalidated.set(true);
                    self.target_index_invalidated.set(true);
                    self.refresh_now();
                })));
            }
        }
        if self.target_index_invalidated.replace(false) {
            self.refresh_target_index();
        }
        let scroll_top = self.pending_scroll_top.take().unwrap_or_else(|| dom::scroll_top(&container));
        let height = self.visible_viewport_height.get();
        // Setting equal edges keeps the ones there are.
        self.edges.set(self.target_index.with(|index| index.select_edges(scroll_top, height)));
        self.measured.set(true);
    }

    fn schedule_refresh(self, scope: RefreshScope) {
        match scope {
            RefreshScope::Geometry => {
                self.geometry_invalidated.set(true);
                self.target_index_invalidated.set(true);
                self.geometry_settle_suppressed.set(false);
                self.geometry_settle_armed.set(false);
                later(self.geometry_settle_timer.take());
            }
            RefreshScope::Targets => {
                self.target_index_invalidated.set(true);
                if self.geometry_settle_armed.get() {
                    self.geometry_invalidated.set(true);
                }
            }
            RefreshScope::Scroll => {}
        }
        if self.scroller.viewport().is_none() {
            return self.refresh_now();
        }
        if self.frame.with(Option::is_some) {
            return;
        }
        self.frame.set(Some(Frame::next(move |_| {
            self.frame.set(None);
            self.refresh_now();
        })));
    }

    fn align_target(self, id: &Str, direction: VerticalEdge, animate: bool) -> bool {
        let get_target_node = self.given.with(|given| given.get_target_node.clone());
        let Some(target) = get_target_node.call(id.clone()) else { return false };
        align_mounted_target(self.scroller, &target, direction, animate)
    }

    fn scroll_to_edge(self, id: Str, direction: VerticalEdge) {
        let smooth = || rx::untracked(|| accessibility().use_smooth_scrolling());
        let scroll_to_target = self.given.with(|given| given.scroll_to_target.clone());
        if scroll_to_target.call((id.clone(), direction)) {
            self.schedule_refresh(RefreshScope::Geometry);
            if self.scroller.viewport().is_none() {
                return;
            }
            self.target_alignment_frame.set(Some(Frame::next(with!((id) move |_| {
                self.target_alignment_frame.set(None);
                self.align_target(&id, direction, smooth());
                self.schedule_refresh(RefreshScope::Geometry);
            }))));
        } else if !self.align_target(&id, direction, smooth()) {
            return self.schedule_refresh(RefreshScope::Geometry);
        }
        self.schedule_refresh(RefreshScope::Scroll);
        if self.scroller.viewport().is_none() {
            return;
        }
        self.settle_timer.set(Some(Timer::after(SETTLE_REFRESH_DELAY_MS, move || {
            later(self.settle_timer.take());
            self.align_target(&id, direction, false);
            self.schedule_refresh(RefreshScope::Geometry);
        })));
    }

    fn stop(self) {
        self.frame.set(None);
        self.target_alignment_frame.set(None);
        self.settle_timer.set(None);
        self.geometry_settle_timer.set(None);
        self.geometry_settle_armed.set(false);
        self.geometry_settle_suppressed.set(false);
    }
}

#[component]
pub fn FloatingUnreadIndicators(
    label: Str,
    scroller: ScrollerHandle,
    /// Another list in the same scroller begins anew.
    scroller_identity: Str,
    targets: Shared<FloatingUnreadTarget>,
    get_target_node: Callback<Str, Option<HtmlElement>>,
    /// Measured again when this changes.
    measurement_revision: u64,
    get_target_bounds: Callback<Vec<FloatingUnreadTarget>, FxHashMap<Str, FloatingUnreadTargetBounds>>,
    /// Answers whether it could.
    scroll_to_target: Callback<(Str, VerticalEdge), bool>,
) -> Node {
    let targets_signature = use_memo(targets.clone(), || {
        let parts: Vec<_> = targets.iter().map(|target| format!("{}:{}", target.id, target.severity.name())).collect();
        parts.join("|")
    });
    let given = Given { targets, get_target_node, get_target_bounds, scroll_to_target };
    let latest = use_ref(|| given.clone());
    latest.set(given);
    let indicators = Indicators {
        scroller,
        given: latest,
        edges: use_state(FloatingUnreadEdges::default),
        measured: use_state(|| false),
        frame: use_ref(|| None),
        target_alignment_frame: use_ref(|| None),
        settle_timer: use_ref(|| None),
        geometry_settle_timer: use_ref(|| None),
        geometry_settle_armed: use_ref(|| false),
        geometry_settle_suppressed: use_ref(|| false),
        geometry_invalidated: use_ref(|| true),
        target_index_invalidated: use_ref(|| true),
        visible_viewport_height: use_ref(|| 0.0),
        target_bounds_cache: use_ref(FxHashMap::default),
        pending_scroll_top: use_ref(|| None),
        target_index: use_ref(FloatingUnreadTargetIndex::default),
    };

    use_layout_effect((scroller, scroller_identity), move || {
        let Some(container) = scroller.viewport() else {
            indicators.show_nothing();
            return None;
        };
        indicators.geometry_invalidated.set(true);
        indicators.target_index_invalidated.set(true);
        indicators.refresh_now();
        let layout_changed = move || indicators.schedule_refresh(RefreshScope::Geometry);
        let scrolled = Listener::with(&container, "scroll", Listen::PASSIVE, with!((container) move |_: web::Event| {
            indicators.pending_scroll_top.set(Some(dom::scroll_top(&container)));
            indicators.schedule_refresh(RefreshScope::Scroll);
        }));
        let resized = Listener::new(&dom::window(), "resize", move |_: web::Event| layout_changed());
        let sizes = ResizeWatch::new(&[&container], move |_| layout_changed());
        for element in scroll_content_elements(&container) {
            sizes.observer().observe(&element);
        }
        Some(((scrolled, resized, sizes), move || indicators.stop()))
    });
    use_layout_effect(measurement_revision, move || indicators.schedule_refresh(RefreshScope::Geometry));
    use_layout_effect(targets_signature, move || indicators.schedule_refresh(RefreshScope::Targets));

    let edges = indicators.edges.get();
    let visible_edges = [(VerticalEdge::Top, edges.top), (VerticalEdge::Bottom, edges.bottom)];
    let render_visible_edge = |direction: VerticalEdge, edge: MeasuredFloatingUnreadTarget| {
        let FloatingUnreadTarget { id, severity } = edge.target;
        let slot_position_class_name = match direction {
            VerticalEdge::Top => styles::slotTop,
            VerticalEdge::Bottom => styles::slotBottom,
        };
        jsx! {
            <flx-app-floating-unread-indicators-slot key={format!("{}:{id}:{}", direction.name(), severity.name())}
                className={cx!["flx-element", styles::slot, slot_position_class_name]}
                data-flx="app.floating-unread-indicators.render-visible-edge.slot">
                <FloatingUnreadPill label={&label} severity={severity} direction={direction}
                    onClick={move || indicators.scroll_to_edge(id.clone(), direction)} />
            </flx-app-floating-unread-indicators-slot>
        }
    };
    jsx! {
        <flx-app-floating-unread-indicators-layer className={cx!["flx-element", styles::layer]}
            data-flx="app.floating-unread-indicators.layer">
            {indicators.measured.get().then(|| jsx! {
                <AnimatePresence initial={false}>
                    {visible_edges.into_iter()
                        .filter_map(|(direction, edge)| Some(render_visible_edge(direction, edge?)))
                        .collect::<Vec<_>>()}
                </AnimatePresence>
            })}
        </flx-app-floating-unread-indicators-layer>
    }
}
