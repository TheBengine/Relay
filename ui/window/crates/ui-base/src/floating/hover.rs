// SPDX-License-Identifier: AGPL-3.0-or-later
// After useHover, safePolygon and useFocus of @floating-ui/react

use super::elements::*;
use super::geometry::Rect;
use super::interactions::{target_of, Interaction, Reason, FOCUS_GUARD};
use super::use_floating::Floating;
use super::{Placement, Side};
use crate::utils::later;
use std::cell::Cell;
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;

/// What [`use_hover`] waits for.
#[derive(Clone)]
pub struct Hover {
    pub enabled: bool,
    /// Milliseconds, asked each time.
    pub open_delay: Callback<(), i32>,
    pub close_delay: i32,
    /// `handleClose: safePolygon({buffer, requireIntent: false})`: stays open
    /// while the pointer is on its way to the floating thing.
    pub safe_polygon: Option<f64>,
    /// Not for touch.
    pub mouse_only: bool,
}
impl Default for Hover {
    fn default() -> Self {
        Self { enabled: true, open_delay: Callback::new(|()| 0), close_delay: 0, safe_polygon: None, mouse_only: false }
    }
}

fn is_mouse_like(pointer: Option<&str>) -> bool {
    matches!(pointer, None | Some("" | "mouse" | "pen"))
}

#[derive(Clone)]
struct Hovering {
    floating: Floating,
    how: Hover,
    pointer: Ref<Option<String>>,
    timer: Ref<Option<Timer>>,
    /// Follows the pointer on its way over.
    following: Ref<Option<Listener>>,
}

impl Hovering {
    fn is_clicked_open(&self) -> bool {
        self.floating.shared.with(|shared| {
            shared.open_event.as_ref().is_some_and(|event| matches!(event.type_().as_str(), "click" | "mousedown"))
        })
    }
    fn is_open_by_hover(&self) -> bool {
        self.floating.shared.with(|shared| {
            shared.open_event.as_ref().is_some_and(|event| event.type_().contains("mouse") && event.type_() != "mousedown")
        })
    }
    fn delay(&self, ms: impl FnOnce() -> i32) -> i32 {
        let pointer = self.pointer.get();
        if is_mouse_like(pointer.as_deref()) { ms() } else { 0 }
    }
    fn stop_timer(&self) {
        later(self.timer.take());
    }
    fn stop_following(&self) {
        later(self.following.take());
    }
    fn close(&self, event: &web::Event, at_once: bool, reason: Reason) {
        let delay = self.delay(|| self.how.close_delay);
        if delay != 0 && self.following.with(Option::is_none) {
            let (floating, event) = (self.floating.clone(), event.clone());
            later(self.timer.replace(Some(Timer::after(delay, move || floating.change_open(false, Some(&event), reason)))));
        } else if at_once {
            self.stop_timer();
            self.floating.change_open(false, Some(event), reason);
        }
    }

    fn enter(&self, event: &web::MouseEvent) {
        self.stop_timer();
        if self.how.mouse_only && !is_mouse_like(self.pointer.get().as_deref()) {
            return;
        }
        let delay = self.delay(|| self.how.open_delay.run());
        if delay != 0 {
            let (floating, event) = (self.floating.clone(), event.clone());
            later(self.timer.replace(Some(Timer::after(delay, move || {
                if !floating.is_open_now() {
                    floating.change_open(true, Some(&event), Reason::Hover);
                }
            }))));
        } else if !self.floating.open {
            self.floating.change_open(true, Some(event), Reason::Hover);
        }
    }

    fn leave(&self, event: &web::MouseEvent) {
        if self.is_clicked_open() {
            return;
        }
        let Some(buffer) = self.how.safe_polygon else {
            let stays = self.pointer.with(|pointer| pointer.as_deref() == Some("touch"))
                && contains(self.floating.elements.floating.as_ref(), event.related_target().as_ref().map(|to| to.unchecked_ref()));
            if !stays {
                self.close(event, true, Reason::Hover);
            }
            return;
        };
        if !self.floating.open {
            self.stop_timer();
        }
        let way = self.way(event, buffer, Reason::SafePolygon);
        let listener = Listener::new(&self.floating.document(), "mousemove", move |event: web::MouseEvent| way(&event));
        later(self.following.replace(Some(listener)));
    }

    /// Without another movement of the pointer, such as after scrolling.
    fn scrolled_away(&self, event: &web::MouseEvent) {
        if let Some(buffer) = self.how.safe_polygon.filter(|_| !self.is_clicked_open()) {
            self.way(event, buffer, Reason::Hover)(event);
        }
    }

    fn way(&self, left: &web::MouseEvent, buffer: f64, reason: Reason) -> impl Fn(&web::MouseEvent) + 'static {
        let latest = self.floating.shared.with(|shared| shared.latest.clone());
        let from = (f64::from(left.client_x()), f64::from(left.client_y()));
        let (this, left, landed) = (self.clone(), left.clone(), self.landed());
        move |event| {
            let Some((placement, elements)) = &latest else { return };
            let (Some(reference), Some(floating)) = (&elements.dom_reference, &elements.floating) else { return };
            if has_left(event, from, reference, floating, *placement, buffer, &landed) {
                this.stop_following();
                if !this.is_clicked_open() {
                    this.close(&left, true, reason);
                }
            }
        }
    }

    /// As in the source it is kept from one way to the next.
    fn landed(&self) -> Rc<Cell<bool>> {
        self.floating.shared.update(|shared| shared.landed.clone())
    }
}

impl Floating {
    pub(crate) fn is_open_now(&self) -> bool {
        self.shared.with(|shared| shared.open)
    }
}

/// `useHover(context, {delay, handleClose, mouseOnly})`: opens under the pointer.
pub fn use_hover(floating: &Floating, how: Hover) -> Interaction {
    let hovering = Hovering {
        floating: floating.clone(),
        how: how.clone(),
        pointer: use_ref(|| None),
        timer: use_ref(|| None),
        following: use_ref(|| None),
    };
    // The newest options, also for listeners of an earlier render.
    let options = use_ref(|| how.clone());
    options.set(how.clone());
    let newest = with!((hovering) move || Hovering { how: options.get(), ..hovering.clone() });
    let (enabled, open) = (how.enabled, floating.open);
    use_effect(enabled, with!((hovering) move || {
        enabled.then(|| hovering.floating.bus.clone().on_change(move |change| {
            if !change.open {
                hovering.stop_timer();
            }
        }))
    }));
    use_effect((floating.elements.floating.clone(), open, enabled), with!((hovering) move || {
        if !enabled || !open || hovering.how.safe_polygon.is_none() {
            return None;
        }
        let root = hovering.floating.document().document_element()?;
        Some(Listener::new(&root, "mouseleave", move |event: web::MouseEvent| {
            if hovering.is_open_by_hover() {
                hovering.floating.change_open(false, Some(&event), Reason::Hover);
            }
        }))
    }));
    // On the elements themselves: `mouseenter` made of `mouseover` misses the way out of a disabled child.
    use_effect((floating.clone(), enabled, how.mouse_only), with!((newest) move || {
        let mut listeners = Vec::new();
        let now = newest();
        let Some(reference) = now.floating.elements.dom_reference.clone().filter(|_| enabled) else { return listeners };
        let mut listen = |on: &Element, kind: &'static str, once: bool, run: fn(&Hovering, &web::MouseEvent)| {
            let options = Listen { once, ..Listen::default() };
            listeners.push(Listener::with(on, kind, options, with!((newest) move |event: web::MouseEvent| run(&newest(), &event))));
        };
        if open {
            listen(&reference, "mouseleave", false, Hovering::scrolled_away);
        }
        listen(&reference, "mousemove", true, Hovering::enter);
        listen(&reference, "mouseenter", false, Hovering::enter);
        listen(&reference, "mouseleave", false, Hovering::leave);
        if let Some(floating) = &now.floating.elements.floating {
            listen(floating, "mouseleave", false, Hovering::scrolled_away);
            listen(floating, "mouseenter", false, |hovering, _| hovering.stop_timer());
            listen(floating, "mouseleave", false, |hovering, event| {
                if !hovering.is_clicked_open() {
                    hovering.close(event, false, Reason::Hover);
                }
            });
        }
        listeners
    }));
    use_layout_effect(open, with!((hovering) move || {
        if !open {
            hovering.pointer.set(None);
            hovering.stop_following();
        }
    }));
    use_effect((enabled, floating.elements.dom_reference.clone()), with!((hovering) move || {
        move || {
            hovering.stop_following();
            hovering.stop_timer();
        }
    }));
    if !enabled {
        return Interaction::default();
    }
    let pointer = hovering.pointer;
    let remember = move |e: PointerEvent| pointer.set(Some(e.pointer_type()));
    Interaction { reference: Attrs::new().on("pointerdown", remember).on("pointerenter", remember), floating: Attrs::new() }
}

/// Whether the pointer goes somewhere else than to the floating thing.
fn has_left(
    event: &web::MouseEvent,
    (x, y): (f64, f64),
    reference: &Element,
    floating: &Element,
    placement: Placement,
    buffer: f64,
    landed: &Cell<bool>,
) -> bool {
    let point = (f64::from(event.client_x()), f64::from(event.client_y()));
    let target = target_of(event);
    let leaves = event.type_() == "mouseleave";
    let over_floating = contains(Some(floating), target.as_ref());
    let over_reference = contains(Some(reference), target.as_ref());
    let beside: Rect = reference.get_bounding_client_rect().into();
    let rect: Rect = floating.get_bounding_client_rect().into();
    if over_floating {
        landed.set(true);
        if !leaves {
            return false;
        }
    }
    if over_reference {
        landed.set(!leaves);
        if !leaves {
            return false;
        }
    }
    let related = event.related_target();
    if leaves && contains(Some(floating), related.as_ref().map(|to| to.unchecked_ref())) {
        return false;
    }
    let away = match placement.side {
        Side::Top => y >= beside.bottom() - 1.0,
        Side::Bottom => y <= beside.top() + 1.0,
        Side::Left => x >= beside.right() - 1.0,
        Side::Right => x <= beside.left() + 1.0,
    };
    if away {
        return true;
    }
    if is_in_polygon(point, &trough(placement.side, &beside, &rect)) {
        return false;
    }
    let over_reference_rect =
        point.0 >= beside.x && point.0 <= beside.right() && point.1 >= beside.y && point.1 <= beside.bottom();
    (landed.get() && !over_reference_rect) || !is_in_polygon(point, &cone(placement.side, (x, y), &beside, &rect, buffer))
}

type Polygon = [(f64, f64); 4];

/// The rectangle between the two.
fn trough(side: Side, beside: &Rect, rect: &Rect) -> Polygon {
    let across = if rect.width > beside.width { beside } else { rect };
    let along = if rect.height > beside.height { beside } else { rect };
    let (left, right, top, bottom) = (across.left(), across.right(), along.top(), along.bottom());
    match side {
        Side::Top => [(left, beside.top() + 1.0), (left, rect.bottom() - 1.0), (right, rect.bottom() - 1.0), (right, beside.top() + 1.0)],
        Side::Bottom => [(left, rect.top() + 1.0), (left, beside.bottom() - 1.0), (right, beside.bottom() - 1.0), (right, rect.top() + 1.0)],
        Side::Left => [(rect.right() - 1.0, bottom), (rect.right() - 1.0, top), (beside.left() + 1.0, top), (beside.left() + 1.0, bottom)],
        Side::Right => [(beside.right() - 1.0, bottom), (beside.right() - 1.0, top), (rect.left() + 1.0, top), (rect.left() + 1.0, bottom)],
    }
}

/// From where the pointer left to the near edge of the floating thing.
fn cone(side: Side, (x, y): (f64, f64), beside: &Rect, rect: &Rect, buffer: f64) -> Polygon {
    let wider = rect.width > beside.width;
    let taller = rect.height > beside.height;
    let from_right = x > rect.right() - rect.width / 2.0;
    let from_bottom = y > rect.bottom() - rect.height / 2.0;
    let spread = |at: f64, large: bool, far: bool| {
        if large {
            (at + buffer / 2.0, at - buffer / 2.0)
        } else {
            let at = if far { at + buffer * 4.0 } else { at - buffer * 4.0 };
            (at, at)
        }
    };
    // Of the edge that is nearer to the reference the corner on the pointer's side counts less.
    let corners = |near: f64, distant: f64, large: bool, far: bool| match (far, large) {
        (true, true) | (false, true) => (near, near),
        (true, false) => (near, distant),
        (false, false) => (distant, near),
    };
    match side {
        Side::Top | Side::Bottom => {
            let (one, two) = spread(x, wider, from_right);
            let (at, near, distant) = if side == Side::Top {
                (y + buffer + 1.0, rect.bottom() - buffer, rect.top())
            } else {
                (y - buffer, rect.top() + buffer, rect.bottom())
            };
            let (left, right) = corners(near, distant, wider, from_right);
            [(one, at), (two, at), (rect.left(), left), (rect.right(), right)]
        }
        Side::Left | Side::Right => {
            let (one, two) = spread(y, taller, from_bottom);
            let (at, near, distant) = if side == Side::Left {
                (x + buffer + 1.0, rect.right() - buffer, rect.left())
            } else {
                (x - buffer, rect.left() + buffer, rect.right())
            };
            let (top, bottom) = corners(near, distant, taller, from_bottom);
            if side == Side::Left {
                [(top, rect.top()), (bottom, rect.bottom()), (at, one), (at, two)]
            } else {
                [(at, one), (at, two), (top, rect.top()), (bottom, rect.bottom())]
            }
        }
    }
}

fn is_in_polygon((x, y): (f64, f64), polygon: &Polygon) -> bool {
    let mut inside = false;
    let mut last = polygon[3];
    for corner in polygon {
        let ((xi, yi), (xj, yj)) = (*corner, last);
        if (yi >= y) != (yj >= y) && x <= (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        last = *corner;
    }
    inside
}

/// `useFocus(context, {enabled})`: open while the reference has the keyboard's focus.
pub fn use_focus(floating: &Floating, enabled: bool) -> Interaction {
    let floating = floating.clone();
    let blocked = use_ref(|| false);
    let timer = use_ref(|| None::<Timer>);
    let reference = floating.elements.dom_reference.clone();
    let open = floating.open;
    use_effect((reference.clone(), open, enabled), with!((reference) move || {
        let window = reference.as_deref().map_or_else(dom::window, window_of);
        enabled.then(|| Listener::new(&window, "blur", move |_: web::Event| {
            // Coming back to the window does not open it.
            if !open && reference.is_some() && reference == active_element(reference.as_deref()) {
                blocked.set(true);
            }
        }))
    }));
    use_effect(enabled, with!((floating) move || {
        enabled.then(|| floating.bus.on_change(move |change| {
            if change.reason == Reason::EscapeKey {
                blocked.set(true);
            }
        }))
    }));
    use_effect((), move || move || later(timer.take()));
    if !enabled {
        return Interaction::default();
    }
    let attrs = Attrs::new()
        .on("mouseleave", move || blocked.set(false))
        .on("focusin", with!((floating) move |e: FocusEvent| {
            let target = target_of(&e);
            let hidden = target.as_ref().and_then(as_element).is_some_and(|target| !target.matches(":focus-visible").unwrap_or(true));
            if !blocked.get() && !hidden {
                floating.change_open(true, Some(&e), Reason::Focus);
            }
        }))
        .on("focusout", with!((floating) move |e: FocusEvent| {
            blocked.set(false);
            let to = e.related_target().map(|to| to.unchecked_into::<web::Node>());
            let to_guard = to.as_ref().and_then(as_element).is_some_and(|to| {
                to.has_attribute(FOCUS_GUARD) && to.get_attribute("data-type").as_deref() == Some("outside")
            });
            let (floating, reference, event) = (floating.clone(), reference.clone(), web::Event::from(e.native().clone()));
            later(timer.replace(Some(Timer::after(0, move || {
                let active = active_element(reference.as_deref());
                if to.is_none() && active == reference {
                    return;
                }
                let active = active.as_deref();
                let inside = contains(floating.refs.floating.get().as_ref(), active) || contains(reference.as_ref(), active);
                if !inside && !to_guard {
                    floating.change_open(false, Some(&event), Reason::Focus);
                }
            }))));
        }));
    Interaction { reference: attrs, floating: Attrs::new() }
}

/// What has the focus in the document of `node`, also inside shadow roots.
pub(crate) fn active_element(node: Option<&web::Node>) -> Option<Element> {
    let mut active = node.map_or_else(dom::document, document_of).active_element()?;
    while let Some(inner) = active.shadow_root().and_then(|root| root.active_element()) {
        active = inner;
    }
    Some(active)
}
