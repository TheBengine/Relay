// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/ScrollIndicatorOverlay.tsx

use super::floating_unread_edges::VerticalEdge;
use super::scroll_indicator_state_machine::{
    resolve_active_scroll_indicators, ActiveScrollIndicator, ActiveScrollIndicators, ScrollIndicatorSeverity,
    ScrollIndicatorTargetMeasurement,
};
use crate::accessibility::accessibility;
use crate::motion::{self, AnimatePresence, Transition};
use crate::utils::scroll_viewport_geometry::resolve_visible_scroll_viewport_height;
use css::ScrollIndicatorOverlay as styles;
use ui_base::focus_ring::FocusRing;
use ui_base::target;
use view::prelude::*;
use view::web::Element;
use view::MutationWatch;

const SCROLL_TARGET_PADDING_PX: f64 = 12.0;

type GetScrollContainer = Callback<(), Option<HtmlElement>>;

fn scroll_indicator_node_into_visible_viewport(
    container: &HtmlElement,
    node: &Element,
    direction: VerticalEdge,
    behavior: web::ScrollBehavior,
) {
    let (container_rect, node_rect) = (container.get_bounding_client_rect(), node.get_bounding_client_rect());
    let scroll_top = dom::scroll_top(container);
    let top = match direction {
        VerticalEdge::Top => scroll_top + node_rect.top() - container_rect.top() - SCROLL_TARGET_PADDING_PX,
        VerticalEdge::Bottom => {
            scroll_top + node_rect.bottom() - container_rect.top() + SCROLL_TARGET_PADDING_PX
                - resolve_visible_scroll_viewport_height(container)
        }
    };
    let maximum = f64::from(container.scroll_height() - container.client_height()).max(0.0);
    let options = web::ScrollToOptions::new();
    options.set_top(top.max(0.0).min(maximum));
    options.set_behavior(behavior);
    container.scroll_to_with_scroll_to_options(&options);
}

/// Where the node stands, if it and all around it take up room and can be seen.
fn measurable_rect_inside_scroll_content(node: &Element, container: &Element) -> Option<web::DomRect> {
    let own = node.get_bounding_client_rect();
    let mut at = Some(node.clone());
    while let Some(element) = at.filter(|element| element != container) {
        let style = dom::window().get_computed_style(&element).ok()??;
        if style.get_property_value("display").as_deref() == Ok("none")
            || style.get_property_value("visibility").as_deref() == Ok("hidden")
        {
            return None;
        }
        let rect = element.get_bounding_client_rect();
        if rect.bottom() <= rect.top() || rect.right() <= rect.left() {
            return None;
        }
        at = element.parent_element();
    }
    Some(own)
}

fn elements(container: &HtmlElement, selector: &str) -> Vec<Element> {
    let Ok(found) = container.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|index| found.item(index)).map(JsCast::unchecked_into).collect()
}

fn measure_scroll_indicator_targets(container: &HtmlElement) -> Vec<ScrollIndicatorTargetMeasurement> {
    let container_top = container.get_bounding_client_rect().top();
    let scroll_top = dom::scroll_top(container);
    let nodes = elements(container, r#"[data-scroll-indicator="mention"],[data-scroll-indicator="unread"]"#);
    let measured = nodes.iter().enumerate().filter_map(|(order, node)| {
        let severity = ScrollIndicatorSeverity::parse(&node.get_attribute("data-scroll-indicator")?)?;
        let id = node.get_attribute("data-scroll-id").filter(|id| !id.is_empty())?;
        if node.get_client_rects().length() == 0 {
            return None;
        }
        let rect = measurable_rect_inside_scroll_content(node, container)?;
        let (top, bottom) = (scroll_top + rect.top() - container_top, scroll_top + rect.bottom() - container_top);
        Some(ScrollIndicatorTargetMeasurement { id: id.into(), severity, top, bottom, order })
    });
    measured.collect()
}

fn find_scroll_indicator_node(container: &HtmlElement, id: &str) -> Option<Element> {
    elements(container, "[data-scroll-id]")
        .into_iter()
        .find(|node| node.get_attribute("data-scroll-id").as_deref() == Some(id))
}

#[derive(Clone)]
struct EdgeIndicators {
    get_scroll_container: GetScrollContainer,
    active: State<ActiveScrollIndicators>,
    refresh_frame: Ref<Option<Frame>>,
    visible_viewport_height: Ref<f64>,
    layout_invalidated: Ref<bool>,
}

impl EdgeIndicators {
    fn refresh_now(&self) {
        let Some(container) = self.get_scroll_container.run() else {
            return self.active.set(ActiveScrollIndicators::default());
        };
        if self.layout_invalidated.replace(false) {
            self.visible_viewport_height.set(resolve_visible_scroll_viewport_height(&container));
        }
        let targets = measure_scroll_indicator_targets(&container);
        let height = self.visible_viewport_height.get();
        // Setting equal indicators keeps the ones there are.
        self.active.set(resolve_active_scroll_indicators(dom::scroll_top(&container), height, &targets));
    }

    fn schedule_refresh(&self, invalidate_layout: bool) {
        if invalidate_layout {
            self.layout_invalidated.set(true);
        }
        if self.get_scroll_container.run().is_none() {
            return self.refresh_now();
        }
        if self.refresh_frame.with(Option::is_some) {
            return;
        }
        let this = self.clone();
        self.refresh_frame.set(Some(Frame::next(move |_| {
            this.refresh_frame.set(None);
            this.refresh_now();
        })));
    }

    /// Everything that may move or change an indicator.
    fn watch(&self, container: &HtmlElement) -> impl view::IntoCleanup {
        let sizes = ResizeWatch::new(&[container], {
            let (this, container) = (self.clone(), container.clone());
            move |entries| this.schedule_refresh(entries.iter().any(|entry| entry.target() == *container))
        });
        if let Some(content) = container.first_element_child() {
            sizes.observer().observe(&content);
        }
        let names = |names: &[&str]| names.iter().map(|name| JsValue::from_str(name)).collect::<js_sys::Array>();
        let content_options = web::MutationObserverInit::new();
        content_options.set_attributes(true);
        content_options.set_child_list(true);
        content_options.set_subtree(true);
        content_options.set_attribute_filter(&names(&["data-scroll-indicator", "data-scroll-id", "class", "style"]));
        let this = self.clone();
        let content = MutationWatch::new(container, &content_options, move |_| this.schedule_refresh(false));
        let layout_options = web::MutationObserverInit::new();
        layout_options.set_attributes(true);
        layout_options.set_attribute_filter(&names(&["class", "style"]));
        let this = self.clone();
        let layout = MutationWatch::new(container, &layout_options, move |_| this.schedule_refresh(true));
        let mut ancestor = container.parent_element();
        while let Some(element) = ancestor {
            let _ = layout.observer().observe_with_options(&element, &layout_options);
            ancestor = element.parent_element();
        }
        let refresh_frame = self.refresh_frame;
        ((sizes, content, layout), move || refresh_frame.set(None))
    }
}

fn use_scroll_edge_indicators(
    get_scroll_container: GetScrollContainer,
    scroll_container_identity: Str,
    dependencies: Str,
) -> EdgeIndicators {
    let indicators = EdgeIndicators {
        get_scroll_container: get_scroll_container.clone(),
        active: use_state(ActiveScrollIndicators::default),
        refresh_frame: use_ref(|| None),
        visible_viewport_height: use_ref(|| 0.0),
        layout_invalidated: use_ref(|| true),
    };
    let place = (get_scroll_container, scroll_container_identity);
    use_layout_effect(
        (place.clone(), dependencies),
        with!((indicators) move || {
            indicators.layout_invalidated.set(true);
            indicators.refresh_now();
        }),
    );
    use_layout_effect(
        place.clone(),
        with!((indicators) move || Some(indicators.watch(&indicators.get_scroll_container.run()?))),
    );
    use_effect(
        place,
        with!((indicators) move || {
            let container = indicators.get_scroll_container.run()?;
            let scrolled = with!((indicators) move |_: web::Event| indicators.schedule_refresh(false));
            let resized = move |_: web::Event| indicators.schedule_refresh(true);
            Some((
                Listener::with(&container, "scroll", Listen::PASSIVE, scrolled),
                Listener::new(&dom::window(), "resize", resized),
            ))
        }),
    );
    indicators
}

#[component]
fn FloatingScrollIndicator(label: Node, severity: ScrollIndicatorSeverity, on_click: Callback) -> Node {
    let prefers_reduced_motion = accessibility().use_reduced_motion();
    let severity_class_name = match severity {
        ScrollIndicatorSeverity::Mention => styles::indicatorMention,
        ScrollIndicatorSeverity::Unread => styles::indicatorBrand,
    };
    let shown = target! { "opacity" => 1, "y" => 0, "scale" => 1 };
    let gone = target! { "opacity" => i32::from(prefers_reduced_motion), "y" => 0, "scale" => 1 };
    let aria_label = match &label {
        Node::Text(text) => Some(text.clone()),
        _ => None,
    };
    jsx! {
        <FocusRing offset={-2.0} data-flx="app.scroll-indicator-overlay.floating-scroll-indicator.focus-ring">
            <motion::Button type="button" className={cx![styles::indicator, severity_class_name]} onClick={on_click}
                initial={&shown} animate={&shown} exit={gone.with_transition(Transition::none())}
                transition={Transition::none()}
                whileHover={(!prefers_reduced_motion).then(|| target! { "scale" => 1.05 })}
                whileTap={(!prefers_reduced_motion).then(|| target! { "y" => 1 })}
                aria-label={aria_label}
                data-flx="app.scroll-indicator-overlay.floating-scroll-indicator.indicator.click.button">
                {&label}
            </motion::Button>
        </FocusRing>
    }
}

/// Finds its targets itself: everything in the container with `data-scroll-indicator` and `data-scroll-id`.
#[component]
pub fn ScrollIndicatorOverlay(
    get_scroll_container: Callback<(), Option<HtmlElement>>,
    /// Another list in the same container begins anew.
    scroll_container_identity: Str,
    /// Measured again when this changes: the values of the source's list, written as one text.
    #[default(Str::default())]
    dependencies: Str,
    label: Node,
) -> Node {
    let indicators = use_scroll_edge_indicators(get_scroll_container, scroll_container_identity, dependencies);
    let scroll_indicator_into_view = with!((indicators) move |indicator: &ActiveScrollIndicator| {
        let Some(container) = indicators.get_scroll_container.run() else { return indicators.refresh_now() };
        let Some(node) = find_scroll_indicator_node(&container, &indicator.target.id) else {
            return indicators.refresh_now();
        };
        let smooth = rx::untracked(|| accessibility().use_smooth_scrolling());
        let behavior = if smooth { web::ScrollBehavior::Smooth } else { web::ScrollBehavior::Auto };
        scroll_indicator_node_into_visible_viewport(&container, &node, indicator.direction, behavior);
        indicators.schedule_refresh(false);
    });
    let ActiveScrollIndicators { top, bottom } = indicators.active.get();
    let render_indicator = |active: ActiveScrollIndicator| {
        let slot_position_class_name = match active.direction {
            VerticalEdge::Top => styles::indicatorSlotTop,
            VerticalEdge::Bottom => styles::indicatorSlotBottom,
        };
        let severity = active.target.severity;
        jsx! {
            <div key={format!("{}:{}:{}", active.direction.name(), active.target.id, severity.name())}
                className={cx![styles::indicatorSlot, slot_position_class_name]}
                data-flx="app.scroll-indicator-overlay.indicator-slot">
                <FloatingScrollIndicator severity={severity} label={&label}
                    onClick={with!((scroll_indicator_into_view) move || scroll_indicator_into_view(&active))} />
            </div>
        }
    };
    jsx! {
        <div className={styles::scrollIndicatorLayer} data-flx="app.scroll-indicator-overlay.scroll-indicator-layer">
            <AnimatePresence initial={false}>
                {[top, bottom].into_iter().flatten().map(render_indicator).collect::<Vec<_>>()}
            </AnimatePresence>
        </div>
    }
}
