// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/floating-ui-react/{safePolygon,hooks/useHover*}

use super::placing::Rect;
use super::state::MenuRef;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_base::floating::Side;
use view::prelude::*;

const OPENS_AFTER_MS: i32 = 100;
/// Slower than this (pixels per millisecond) the pointer is not on its way to the submenu.
const SLOW: f64 = 0.1;
const BUFFER: f64 = 0.5;

/// What the pointer does to a submenu.
pub struct Hover {
    /// Until the pointer has moved or pressed in the submenu; from then on leaving does not close it.
    pub enabled: Obs<bool>,
    /// The pointer moved in this menu, so its submenus may open. It can stand on one merely because the menu opened there.
    pub moved: Cell<bool>,
    pub is_touch: Cell<bool>,
    /// Only one that entered the trigger opens the submenu by resting there.
    entered: Cell<bool>,
    resting: Cell<bool>,
    opens: RefCell<Option<Timer>>,
    rests: RefCell<Option<Timer>>,
    way: RefCell<Option<Rc<Way>>>,
    follows: RefCell<Option<Listener>>,
    /// The other items do not feel the pointer while it is on its way.
    shield: RefCell<Option<[HtmlElement; 3]>>,
}
impl Default for Hover {
    fn default() -> Self {
        Self {
            enabled: Obs::new(true),
            moved: Cell::default(),
            is_touch: Cell::default(),
            entered: Cell::default(),
            resting: Cell::default(),
            opens: RefCell::default(),
            rests: RefCell::default(),
            way: RefCell::default(),
            follows: RefCell::default(),
            shield: RefCell::default(),
        }
    }
}

impl MenuRef {
    pub(super) fn is_hover_enabled(&self) -> bool {
        rx::untracked(|| self.hover.enabled.get())
    }
    pub(super) fn set_hover_enabled(&self, enabled: bool) {
        self.hover.enabled.set(enabled);
        if !enabled {
            self.clear_shield();
        }
    }
    fn was_opened_by_press(&self) -> bool {
        matches!(self.opened_by.borrow().as_deref(), Some("click" | "mousedown"))
    }
    pub(super) fn was_opened_by_hover(&self) -> bool {
        self.opened_by.borrow().as_deref().is_some_and(|kind| kind.contains("mouse") && kind != "mousedown")
    }

    pub(super) fn closed_for_hover(&self) {
        let hover = &self.hover;
        if self.is_hover_enabled() {
            self.forget_way();
            hover.opens.take();
            hover.rests.take();
            hover.entered.set(false);
        }
        hover.is_touch.set(false);
        hover.resting.set(false);
        hover.moved.set(false);
        self.clear_shield();
        hover.enabled.set(true);
    }

    fn forget_way(&self) {
        self.hover.follows.take();
        self.hover.way.take();
    }

    pub(super) fn clear_shield(&self) {
        for element in self.hover.shield.take().into_iter().flatten() {
            let _ = element.style().remove_property("pointer-events");
        }
    }
    pub(super) fn raise_shield(&self) {
        let Some(parent) = &self.parent else { return };
        for submenu in parent.all_submenus() {
            submenu.clear_shield();
        }
        let parts = (parent.positioner.borrow().clone(), self.trigger.borrow().clone(), self.positioner.borrow().clone());
        let (Some(list), Some(trigger), Some(positioner)) = parts else { return };
        for (element, value) in [(&list, "none"), (&trigger, "auto"), (&positioner, "auto")] {
            let _ = element.style().set_property("pointer-events", value);
        }
        self.hover.shield.replace(Some([list, trigger, positioner]));
    }

    fn open_if_moved(&self, kind: &str) {
        if self.parent.as_ref().is_some_and(|parent| parent.hover.moved.get()) {
            self.open_by(kind.into(), false);
        }
    }

    /// The pointer came onto the trigger.
    fn pointer_enters(&self, kind: String) {
        self.hover.opens.take();
        self.hover.entered.set(true);
        if self.hover.is_touch.get() {
            return;
        }
        let was_open = self.is_open();
        let menu = self.clone();
        let run = move || if !was_open { menu.open_if_moved(&kind) };
        self.hover.opens.replace(Some(Timer::after(OPENS_AFTER_MS, run)));
    }

    /// It moves there.
    pub(super) fn pointer_moves(&self, event: &MouseEvent) {
        let hover = &self.hover;
        if !self.is_hover_enabled() || hover.is_touch.get() || self.is_open() {
            return;
        }
        let (x, y) = (event.movement_x(), event.movement_y());
        if hover.resting.get() && x * x + y * y < 2 {
            return;
        }
        hover.resting.set(true);
        let menu = self.clone();
        let run = move || {
            menu.hover.resting.set(false);
            if !menu.was_opened_by_press() && menu.hover.entered.get() && !menu.is_open() {
                menu.open_if_moved("mousemove");
            }
        };
        hover.rests.replace(Some(Timer::after(OPENS_AFTER_MS, run)));
    }

    fn stop_resting(&self) {
        self.hover.rests.take();
        self.hover.resting.set(false);
    }

    /// It left the trigger: the submenu stays as long as it is on its way there.
    fn pointer_leaves(&self, event: &web::MouseEvent) {
        if self.was_opened_by_press() {
            self.clear_shield();
            return;
        }
        self.forget_way();
        self.stop_resting();
        if !self.is_open() {
            self.hover.opens.take();
        }
        let way = Rc::new(Way::new(f64::from(event.client_x()), f64::from(event.client_y())));
        self.hover.way.replace(Some(way.clone()));
        let follow = with!((way) {
            let menu = self.clone();
            move |event: web::MouseEvent| way.pointer_at(&menu, &event, false)
        });
        self.hover.follows.replace(Some(Listener::new(&dom::document(), "mousemove", follow)));
        way.pointer_at(self, event, true);
    }

    fn close_for_way(&self) {
        self.clear_shield();
        self.forget_way();
        if self.is_hover_enabled() && !self.was_opened_by_press() {
            self.hover.opens.take();
            self.close();
        }
    }
}

/// Listens on the trigger; for as long as the pointer may open and close the submenu.
pub fn watch_trigger(menu: &MenuRef, trigger: &HtmlElement) -> impl view::IntoCleanup + use<> {
    let (menu, trigger) = (menu.clone(), trigger.clone());
    let enters = with!((menu) move |event: web::MouseEvent| menu.pointer_enters(event.type_()));
    let once = Listen { once: true, ..Listen::default() };
    let listeners = vec![
        Listener::with(&trigger, "mousemove", once, enters.clone()),
        Listener::new(&trigger, "mouseenter", enters),
        Listener::new(&trigger, "mouseleave", with!((menu) move |event: web::MouseEvent| menu.pointer_leaves(&event))),
        // Chrome can leave out `mouseleave` when the pointer is fast.
        Listener::new(&trigger, "mouseout", with!((menu, trigger) move |event: web::MouseEvent| {
            let to = event.related_target().and_then(|to| to.dyn_into::<web::Node>().ok());
            if !trigger.contains(to.as_ref()) {
                menu.hover.opens.take();
                menu.stop_resting();
            }
        })),
    ];
    with!((menu) move || {
        drop(listeners);
        menu.forget_way();
    })
}

/// Listens on the submenu itself, as long as the pointer has not settled in it.
pub fn watch_popup(menu: &MenuRef, popup: &HtmlElement) -> impl view::IntoCleanup + use<> {
    let menu = menu.clone();
    (
        Listener::new(popup, "mouseenter", with!((menu) move |_: web::MouseEvent| {
            menu.hover.opens.take();
            menu.clear_shield();
        })),
        Listener::new(popup, "mouseleave", with!((menu) move |event: web::MouseEvent| {
            if !menu.open_submenus().is_empty() {
                return;
            }
            let way = menu.hover.way.borrow().clone();
            if let Some(way) = way {
                way.pointer_at(&menu, &event, true);
                return;
            }
            menu.clear_shield();
            if menu.was_opened_by_hover() {
                menu.hover.opens.take();
                menu.close();
            }
        })),
    )
}

/// The way from the trigger to the submenu, from where the pointer left it.
struct Way {
    x: f64,
    y: f64,
    arrived: Cell<bool>,
    last: Cell<Option<(f64, f64)>>,
    last_time: Cell<f64>,
    gives_up: RefCell<Option<Timer>>,
}

fn now() -> f64 {
    dom::window().performance().map_or(0.0, |performance| performance.now())
}

impl Way {
    fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            arrived: Cell::new(false),
            last: Cell::new(None),
            last_time: Cell::new(now()),
            gives_up: RefCell::default(),
        }
    }

    fn is_slow(&self, x: f64, y: f64) -> bool {
        let time = now();
        let took = time - self.last_time.get();
        let last = self.last.replace(Some((x, y)));
        self.last_time.set(time);
        last.is_some_and(|(last_x, last_y)| {
            took != 0.0 && (x - last_x).powi(2) + (y - last_y).powi(2) < (took * SLOW).powi(2)
        })
    }

    fn pointer_at(&self, menu: &MenuRef, event: &web::MouseEvent, leaves: bool) {
        self.gives_up.take();
        let (Some(trigger), Some(popup)) = (menu.trigger.borrow().clone(), menu.positioner.borrow().clone()) else { return };
        let node = |target: Option<web::EventTarget>| target.and_then(|target| target.dyn_into::<web::Node>().ok());
        let target = node(event.target());
        if target.is_some() && popup.contains(target.as_ref()) {
            self.arrived.set(true);
            if !leaves {
                return;
            }
        }
        if target.is_some() && trigger.contains(target.as_ref()) {
            self.arrived.set(!leaves);
            if !leaves {
                return;
            }
        }
        let to = node(event.related_target());
        if leaves && to.is_some() && popup.contains(to.as_ref()) {
            return;
        }
        if !menu.open_submenus().is_empty() {
            return;
        }
        let from = Rect::of(&trigger);
        let to = Rect::of(&popup);
        let side = rx::untracked(|| menu.shown_at.get()).placement.side;
        let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
        // A submenu is always beside its trigger.
        let is_right = side == Side::Right;
        let went_back = if is_right { self.x <= from.x + 1.0 } else { self.x >= from.right() - 1.0 };
        if went_back {
            menu.close_for_way();
            return;
        }
        let (top, bottom) = if to.height > from.height { (from.y, from.bottom()) } else { (to.y, to.bottom()) };
        let (left, right) =
            if is_right { (from.right() - 1.0, to.x + 1.0) } else { (to.right() - 1.0, from.x + 1.0) };
        if x >= left.min(right) && x <= left.max(right) && y >= top && y <= bottom {
            return;
        }
        let on_trigger = x >= from.x && x <= from.right() && y >= from.y && y <= from.bottom();
        if (self.arrived.get() && !on_trigger) || (!leaves && self.is_slow(x, y)) {
            menu.close_for_way();
            return;
        }
        if !is_inside((x, y), &self.corners(to, from, is_right)) {
            menu.close_for_way();
        } else if !self.arrived.get() {
            let menu = menu.clone();
            self.gives_up.replace(Some(Timer::after(40, move || {
                if menu.open_submenus().is_empty() {
                    menu.close_for_way();
                }
            })));
        }
    }

    /// From around the pointer to the far and the near edge of the submenu.
    fn corners(&self, to: Rect, from: Rect, is_right: bool) -> [(f64, f64); 4] {
        let is_taller = to.height > from.height;
        let leaves_low = self.y > to.bottom() - to.height / 2.0;
        let (one, two) = if is_taller {
            (self.y + BUFFER / 2.0, self.y - BUFFER / 2.0)
        } else {
            let y = if leaves_low { self.y + BUFFER * 4.0 } else { self.y - BUFFER * 4.0 };
            (y, y)
        };
        let (near, far) =
            if is_right { (to.x + BUFFER, to.right()) } else { (to.right() - BUFFER, to.x) };
        let above = if leaves_low || is_taller { near } else { far };
        let below = if leaves_low && !is_taller { far } else { near };
        if is_right {
            let start = self.x - BUFFER;
            [(start, one), (start, two), (above, to.y), (below, to.bottom())]
        } else {
            let start = self.x + BUFFER + 1.0;
            [(above, to.y), (below, to.bottom()), (start, one), (start, two)]
        }
    }
}

fn is_inside((x, y): (f64, f64), corners: &[(f64, f64); 4]) -> bool {
    let ends = corners.iter().cycle().skip(1);
    let crossed = corners.iter().zip(ends).filter(|((x1, y1), (x2, y2))| {
        (*y1 >= y) != (*y2 >= y) && x <= (x2 - x1) * (y - y1) / (y2 - y1) + x1
    });
    crossed.count() % 2 == 1
}
