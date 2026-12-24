// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tooltip/Tooltip.tsx

use super::tooltip_container::*;
use super::tooltip_state_machine::{Environment, Event, Shown, Snapshot};
use super::*;
use crate::accessibility::accessibility;
use crate::floating::*;
use crate::motion::{self, AnimatePresence, PresenceMode};
use crate::overlay::use_portal_host;
use crate::state::above::is_context_menu_open;
use crate::state::keyboard_mode;
use crate::utils::app_zoom_css_px;
use crate::utils::document_placement::to_document_placement;
use crate::utils::later;
use crate::utils::reduced_motion_animation::{reduced_motion_props, tooltip_motion};
use crate::utils::window_focus_interaction_guard::{can_use, on_window_hover_controls_change_in};
use css::Tooltip as styles;
use std::cell::RefCell;
use view::prelude::*;
use view::web::{Document, Element, Window};
use view::{IntoCleanup, LazyText};

const HOVER_VERIFY_INTERVAL_MS: i32 = 100;

/// What is shown full screen, if `target` stands in it.
pub fn fullscreen_overflow_boundary(target: &Element) -> Option<Element> {
    target.owner_document()?.fullscreen_element().filter(|shown| shown.contains(Some(target)))
}

fn titlebar_inset(target: &Element) -> f64 {
    let titlebar = target.owner_document().and_then(|document| document.query_selector("[data-native-titlebar]").ok().flatten());
    match titlebar {
        Some(titlebar) if !titlebar.contains(Some(target)) => titlebar.get_bounding_client_rect().bottom().max(0.0),
        _ => 0.0,
    }
}

fn tooltip_portal_root(document: &Document) -> Option<HtmlElement> {
    thread_local! {
        static ROOTS: RefCell<Vec<(Document, HtmlElement)>> = const { RefCell::new(Vec::new()) };
    }
    let known = ROOTS.with_borrow(|roots| roots.iter().find(|(known, _)| known == document).map(|(_, root)| root.clone()));
    if known.is_some() {
        return known;
    }
    let root = document.create_element("div").ok()?.unchecked_into::<HtmlElement>();
    root.set_class_name(styles::tooltips);
    let _ = root.set_attribute("data-tooltip-portal-root", "true");
    let _ = document.body()?.append_child(&root);
    // Windows that are closed again are forgotten here.
    ROOTS.with_borrow_mut(|roots| {
        roots.retain(|(known, _)| known.default_view().is_some());
        roots.push((document.clone(), root.clone()));
    });
    Some(root)
}

/// Where tooltips of this document are put; not known yet in the first render.
pub fn use_tooltip_portal_root(enabled: bool, document: &Document) -> Option<HtmlElement> {
    let root = use_state(|| None::<HtmlElement>);
    let host = use_portal_host().filter(|host| host.owner_document().as_ref() == Some(document));
    let (document, has_host) = (document.clone(), host.is_some());
    use_layout_effect((enabled, document.clone(), host.clone()), move || {
        if enabled {
            root.set(if has_host { None } else { tooltip_portal_root(&document) });
        }
    });
    let root = root.get();
    host.or(root).filter(|_| enabled)
}

fn has_accessible_text(node: &Node) -> bool {
    match node {
        Node::Empty => false,
        Node::Text(text) => !text.trim().is_empty(),
        Node::Fragment(_) => node.to_vec().iter().any(has_accessible_text),
        _ => node.attrs().text("aria-hidden").as_deref() != Some("true") && has_accessible_text(&node.children()),
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Placed {
    x: f64,
    y: f64,
    arrow_x: f64,
    arrow_y: f64,
    is_ready: bool,
    side: TooltipPosition,
}

#[derive(Clone, Copy)]
enum Driver {
    Hover,
    Focus,
}

/// What the handlers read of the last render.
#[derive(Clone, Copy)]
struct Now {
    position: TooltipPosition,
    distance: f64,
    delay: i32,
    allow_when_context_menu_open: bool,
    environment: Environment,
    snapshot: Snapshot,
    should_render: bool,
}

#[derive(Clone, Copy)]
struct Tip {
    now: Ref<Now>,
    snapshot: State<Snapshot>,
    placed: State<Placed>,
    target: Ref<Option<HtmlElement>>,
    tooltip: Ref<Option<HtmlElement>>,
    arrow: Ref<Option<HtmlElement>>,
    mounted: Ref<bool>,
    timer: Ref<Option<Timer>>,
    pending_delay: Ref<f64>,
    frame: Ref<Option<Frame>>,
    watching: Ref<Option<Updating>>,
    ignore_next_focus: Ref<bool>,
    pointer_focus_timer: Ref<Option<Timer>>,
}

impl Tip {
    fn document(self) -> Document {
        self.target.with(|target| target.as_ref().and_then(|target| target.owner_document())).unwrap_or_else(dom::document)
    }
    fn window(self) -> Window {
        self.document().default_view().unwrap_or_else(dom::window)
    }
    fn can_use_hover_controls(self) -> bool {
        self.document().document_element().is_some_and(|root| can_use(&root))
    }

    fn send(self, event: Event) {
        if self.mounted.get() {
            self.snapshot.set(rx::untracked(|| self.snapshot.get()).after(event));
        }
    }
    fn refresh_environment(self) {
        let context_menu_open =
            !self.now.with(|now| now.allow_when_context_menu_open) && rx::untracked(|| is_context_menu_open(&self.document()));
        let hover_controls = self.can_use_hover_controls();
        let environment = self.now.update(|now| {
            now.environment = Environment { context_menu_open, hover_controls, ..now.environment };
            now.environment
        });
        self.send(Event::Environment(environment));
    }

    fn reset_position(self) {
        let position = self.now.with(|now| now.position);
        let placed = rx::untracked(|| self.placed.get());
        self.placed.set(Placed { is_ready: false, side: position, ..placed });
    }
    fn dismiss(self) {
        later((self.timer.take(), self.frame.take()));
        let known = self.now.with(|now| now.snapshot);
        if known.shown() == Shown::Hidden && !known.has_driver() && !known.delay_pending {
            return;
        }
        self.send(Event::Dismiss);
        self.reset_position();
    }

    fn place_now(self) {
        let now = self.now.get();
        let (Some(target), Some(tooltip)) = (self.target.get(), self.tooltip.get()) else { return };
        if !now.should_render || !now.environment.has_content {
            return;
        }
        let css = tooltip.style();
        for (name, value) in [("position", "fixed"), ("left", "-9999px"), ("top", "-9999px")] {
            let _ = css.set_property(name, value);
        }
        let boundary = fullscreen_overflow_boundary(&target);
        let inset = if boundary.is_some() { 0.0 } else { titlebar_inset(&target) };
        let within = |padding: Sides| {
            let overflow = Overflow::padding(padding);
            match &boundary {
                Some(boundary) => overflow.within(boundary),
                None => overflow,
            }
        };
        let mut middleware = vec![
            offset(now.distance),
            flip(within(Sides { top: inset, ..Sides::default() })),
            shift(within(Sides { top: inset + 8.0, ..Sides::all(8.0) })),
        ];
        middleware.extend(self.arrow.get().map(arrow));
        let wanted = to_document_placement(Placement { side: now.position, align: None }, Some(&target));
        let at = compute_position(&Reference::from(&target), &tooltip, wanted, Strategy::Fixed, &middleware);
        let arrow = at.data.arrow.unwrap_or_default();
        self.placed.set(Placed {
            x: at.x,
            y: at.y,
            arrow_x: arrow.x.unwrap_or(0.0),
            arrow_y: arrow.y.unwrap_or(0.0),
            is_ready: true,
            side: at.placement.side,
        });
        let _ = css.set_property("left", &app_zoom_css_px(at.x));
        let _ = css.set_property("top", &app_zoom_css_px(at.y));
    }
    fn place(self) {
        later(self.frame.replace(Some(Frame::next(move |_| {
            later(self.frame.take());
            self.place_now();
        }))));
    }

    fn begin(self, driver: Driver) {
        self.refresh_environment();
        let suppressed = tooltip_scroll_suppress_remaining_ms();
        let open_delay = if is_tooltip_handoff_warm() { 0.0 } else { f64::from(self.now.with(|now| now.delay)) };
        let ms = open_delay.max(if suppressed > 0.0 { suppressed + 1.0 } else { 0.0 });
        self.pending_delay.set(ms);
        let delay = ms > 0.0;
        self.send(match driver {
            Driver::Hover => Event::Hover { hovered: true, delay },
            Driver::Focus => Event::Focus { focused: true, delay },
        });
    }
    fn end(self, driver: Driver) {
        self.send(match driver {
            Driver::Hover => Event::Hover { hovered: false, delay: false },
            Driver::Focus => Event::Focus { focused: false, delay: false },
        });
    }

    /// The focus that a press of the pointer brings does not count.
    fn mark_pointer_focus(self) {
        self.ignore_next_focus.set(true);
        later(self.pointer_focus_timer.replace(Some(Timer::after(0, move || {
            later(self.pointer_focus_timer.take());
            self.ignore_next_focus.set(false);
        }))));
    }

    fn handlers(self, is_disabled: bool, is_shown: bool) -> Attrs {
        Attrs::new()
            .also_on("mouseenter", move || if is_disabled { self.end(Driver::Hover) } else { self.begin(Driver::Hover) })
            .also_on("mouseleave", move || self.end(Driver::Hover))
            .also_on("click", move || self.dismiss())
            .also_on_capture("pointerdown", move || self.mark_pointer_focus())
            .also_on_capture("mousedown", move || self.mark_pointer_focus())
            .also_on("focusin", move || {
                let ignored = self.ignore_next_focus.replace(false);
                if ignored {
                    later(self.pointer_focus_timer.take());
                    self.end(Driver::Focus);
                } else {
                    self.begin(Driver::Focus);
                }
                if is_disabled || ignored {
                    self.dismiss();
                }
            })
            .also_on("focusout", move || self.end(Driver::Focus))
            .also_on("keydown", move |e: KeyboardEvent| {
                if e.key() == "Escape" && is_shown {
                    self.dismiss();
                }
            })
    }
}

/// Shows `text` beside its only child while the pointer, or in keyboard mode the focus, is on it.
#[component]
pub fn Tooltip(
    /// Text, or a closure that makes something else.
    text: LazyText,
    #[default(TooltipKind::Normal)] kind: TooltipKind,
    #[default(TooltipPosition::Top)] position: TooltipPosition,
    #[default(0.0)] nudge: f64,
    /// Milliseconds before it opens.
    #[default(0)] delay: i32,
    #[default(8.0)] padding: f64,
    #[default(TooltipMaxWidth::Default)] max_width: TooltipMaxWidth,
    #[default(TooltipSize::Default)] size: TooltipSize,
    /// Opens also when it comes to stand under a pointer that does not move.
    #[default(true)] open_on_mount_hover: bool,
    allow_when_context_menu_open: bool,
    aria_hidden: bool,
    children: Node,
) -> Node {
    let id = use_id();
    let child = children.only();
    let own = child.attrs();
    let has_child = matches!(child, Node::Element(_) | Node::Component(_));
    let is_disabled = child.is_disabled();
    let has_content = match &text {
        LazyText::Text(text) => !text.trim().is_empty(),
        LazyText::Make(_) => true,
    };
    let target = use_ref(|| None::<HtmlElement>);
    let document = target.get().and_then(|target| target.owner_document()).unwrap_or_else(dom::document);
    let can_use_hover_controls = || document.document_element().is_some_and(|root| can_use(&root));
    let context_menu_open = !allow_when_context_menu_open && is_context_menu_open(&document);
    let keyboard_mode = keyboard_mode().enabled();
    let environment = use_memo((is_disabled, context_menu_open, keyboard_mode, has_content), || Environment {
        disabled: is_disabled,
        context_menu_open,
        keyboard_mode,
        hover_controls: can_use_hover_controls(),
        has_content,
    });
    let snapshot = use_state(|| Snapshot::new(environment));
    let model = snapshot.get();
    let shown = model.shown();
    let should_render = shown == Shown::Visible;
    let is_active = shown != Shown::Hidden || model.has_driver();
    let root = use_tooltip_portal_root(should_render, &document);
    let now = Now {
        position,
        distance: padding + nudge,
        delay,
        allow_when_context_menu_open,
        environment,
        snapshot: model,
        should_render,
    };
    let tip = Tip {
        now: use_ref(|| now),
        snapshot,
        placed: use_state(|| Placed { x: 0.0, y: 0.0, arrow_x: 0.0, arrow_y: 0.0, is_ready: false, side: position }),
        target,
        tooltip: use_ref(|| None),
        arrow: use_ref(|| None),
        mounted: use_ref(|| true),
        timer: use_ref(|| None),
        pending_delay: use_ref(|| 0.0),
        frame: use_ref(|| None),
        watching: use_ref(|| None),
        ignore_next_focus: use_ref(|| false),
        pointer_focus_timer: use_ref(|| None),
    };
    tip.now.set(now);
    let is_elsewhere = root.as_ref().is_some_and(|root| root.owner_document() != Some(dom::document()));
    let moves = reduced_motion_props(tooltip_motion(), accessibility().use_reduced_motion() || is_elsewhere);
    let dismiss = use_callback(position, move |()| tip.dismiss());

    use_exclusive_tooltip(should_render, dismiss.clone());
    let is_first = use_ref(|| true);
    use_effect(environment, move || {
        if !is_first.replace(false) {
            tip.send(Event::Environment(environment));
        }
    });
    use_effect(shown, move || {
        later(tip.timer.take());
        (shown == Shown::Delayed).then(|| {
            let ms = tip.pending_delay.get().ceil() as i32;
            tip.timer.set(Some(Timer::after(ms, move || {
                later(tip.timer.take());
                tip.pending_delay.set(0.0);
                tip.send(Event::DelayElapsed);
            })));
            move || later(tip.timer.take())
        })
    });
    use_layout_effect((should_render, position, padding + nudge, has_content), move || {
        let elements = tip.target.get().zip(tip.tooltip.get()).filter(|_| should_render);
        let Some((target, tooltip)) = elements else {
            tip.watching.take();
            return Cleanup::NONE;
        };
        tip.place();
        if target.is_connected() {
            let how = AutoUpdate { ancestor_scroll: false, ..AutoUpdate::default() };
            tip.watching.set(Some(auto_update(&Reference::from(&target), Some(&tooltip), how, move || tip.place())));
        }
        Cleanup::new(move || drop(tip.watching.take()))
    });
    let tooltip_ref = use_callback((), move |node: Option<Element>| {
        let is_there = node.is_some();
        tip.tooltip.set(node.map(JsCast::unchecked_into));
        if is_there && tip.target.with(Option::is_some) {
            tip.place();
        }
    });
    use_effect((should_render, position), move || {
        if !should_render {
            later(tip.frame.take());
            tip.reset_position();
            tip.watching.take();
        }
    });
    use_effect((), move || {
        tip.mounted.set(true);
        move || {
            tip.mounted.set(false);
            later((tip.timer.take(), tip.pointer_focus_timer.take(), tip.frame.take()));
            tip.watching.take();
        }
    });
    use_effect(should_render, move || should_render.then(mark_tooltip_open));
    use_effect((dismiss.clone(), should_render), with!((dismiss) move || {
        should_render.then(|| on_tooltip_scroll_hide(dismiss))
    }));
    use_effect((dismiss, is_active), move || {
        is_active.then(|| {
            let window = tip.window();
            let changed = on_window_hover_controls_change_in(&window, move || {
                tip.refresh_environment();
                if !tip.can_use_hover_controls() {
                    tip.dismiss();
                }
            });
            (changed, Listener::new(&window, "blur", move |_: web::Event| tip.dismiss()))
        })
    });
    use_effect((delay, position, has_child, is_disabled, open_on_mount_hover, allow_when_context_menu_open), move || {
        let is_hovered = || tip.target.with(|target| target.as_ref().is_some_and(|target| target.matches(":hover").unwrap_or(false)));
        if open_on_mount_hover && has_child && !is_disabled && is_hovered() {
            tip.begin(Driver::Hover);
        }
    });
    // Handlers of `view` are not told what happens in another window.
    use_effect((delay, position, has_child, is_disabled), move || {
        let target = tip.target.get().filter(|target| target.owner_document() != Some(dom::document()));
        let Some(target) = target.filter(|_| has_child) else { return Vec::new() };
        let enter = move |_: web::Event| if is_disabled { tip.end(Driver::Hover) } else { tip.begin(Driver::Hover) };
        vec![
            Listener::new(&target, "pointerenter", enter),
            Listener::new(&target, "pointerleave", move |_: web::Event| tip.end(Driver::Hover)),
            Listener::new(&target, "click", move |_: web::Event| tip.dismiss()),
        ]
    });
    use_effect((model.hovered, model.dismissed), move || {
        let looks = model.hovered && !model.dismissed && tip.document() == dom::document();
        looks.then(|| {
            Timer::every(HOVER_VERIFY_INTERVAL_MS, move || {
                let target = tip.target.get();
                if !target.is_some_and(|target| target.matches(":hover").unwrap_or(false)) {
                    // Rendering again ends this timer; not while it runs.
                    view::queue_microtask(move || tip.end(Driver::Hover));
                }
            })
            .into_cleanup()
        })
    });

    if !has_child {
        return Node::Empty;
    }
    let told = own.text("aria-describedby").filter(|told| !told.is_empty());
    let described_by = match told {
        told if !should_render || aria_hidden => told,
        Some(told) => Some(format!("{told} {id}").into()),
        None => Some(id.clone()),
    };
    let is_named = |name: &str| own.text(name).is_some_and(|text| !text.is_empty());
    let mut more = tip.handlers(is_disabled, should_render).set("aria-describedby", described_by);
    if let LazyText::Text(text) = &text {
        if !is_named("aria-label") && !is_named("aria-labelledby") && !has_accessible_text(&child.children()) {
            more = more.set("aria-label", text.clone());
        }
    }
    let trigger = if child.takes_attrs() {
        child.with_attrs(more.refer(target))
    } else {
        jsx! {
            <span className={styles::triggerWrapper} ref={target} data-flx="ui.tooltip.tooltip.trigger-wrapper">
                {child.with_attrs(more)}
            </span>
        }
    };
    let placed = tip.placed.get();
    jsx! {
        <>
            {trigger}
            {should_render.then(|| jsx! {
                <FloatingPortal root={root}>
                    <AnimatePresence mode={PresenceMode::Wait}>
                        <motion::Div key="tooltip" id={id} role={(!aria_hidden).then_some("tooltip")} ref={tooltip_ref}
                            aria-hidden={aria_hidden.then_some("true")}
                            style={style! {
                                "position" => "fixed",
                                "left" => app_zoom_css_px(placed.x),
                                "top" => app_zoom_css_px(placed.y),
                                "z-index" => "var(--z-index-tooltip)",
                                "visibility" => if placed.is_ready { "visible" } else { "hidden" },
                                "pointer-events" => "none",
                            }}
                            data-flx="ui.tooltip.tooltip.tooltip"
                            initial={moves.initial} animate={moves.animate} exit={moves.exit} transition={moves.transition}>
                            <TooltipContainer text={text} kind={kind} position={placed.side} maxWidth={max_width} size={size}
                                arrowRef={tip.arrow} arrowX={placed.arrow_x} arrowY={placed.arrow_y} />
                        </motion::Div>
                    </AnimatePresence>
                </FloatingPortal>
            })}
        </>
    }
}
