// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/gestures

//! `whileHover` and `whileTap`.

use super::frame::drop_later;
use super::state::Kind;
use super::visual::Moving;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{Event, HtmlButtonElement, PointerEvent};

#[derive(Default)]
pub(crate) struct Gestures {
    hover: RefCell<Vec<Listener>>,
    tap: RefCell<Vec<Listener>>,
    /// Until the pointer goes up again.
    held: RefCell<Vec<Listener>>,
    release: RefCell<Vec<Listener>>,
    keys: RefCell<Vec<Listener>>,
    hovered: Cell<bool>,
    down: Cell<bool>,
    /// The pointer left while it was down.
    left: Cell<bool>,
    pressed: Cell<bool>,
    key_down: Cell<bool>,
}

impl Gestures {
    pub(crate) fn end(&self) {
        for list in [&self.hover, &self.tap, &self.held, &self.release, &self.keys] {
            let_go(list);
        }
    }
}
/// One of these listeners may be what runs now.
fn let_go(list: &RefCell<Vec<Listener>>) {
    let old = list.take();
    if !old.is_empty() {
        drop_later(old);
    }
}
fn is_primary(event: &PointerEvent) -> bool {
    if event.pointer_type() == "mouse" { event.button() <= 0 } else { event.is_primary() }
}

impl Moving {
    /// Listens once the element has something to do then; what that is, is read when it happens.
    pub(crate) fn listen(self: &Rc<Self>) {
        let (hover, tap) = {
            let motion = self.motion.borrow();
            (motion.while_hover.is_some(), motion.while_tap.is_some())
        };
        let Some(element) = self.element() else { return };
        let listener = |on: &web::EventTarget, kind: &'static str, run: fn(&Rc<Moving>, &PointerEvent)| {
            let weak = Rc::downgrade(self);
            Listener::with(on, kind, Listen::PASSIVE, move |event: PointerEvent| {
                if let Some(moving) = weak.upgrade() {
                    run(&moving, &event);
                }
            })
        };
        if hover && self.gestures.hover.borrow().is_empty() {
            let listeners = vec![
                listener(&element, "pointerenter", |moving, event| {
                    if event.pointer_type() != "touch" {
                        moving.gestures.left.set(false);
                        moving.gestures.hovered.set(true);
                        moving.gesture(Kind::Hover, true);
                    }
                }),
                listener(&element, "pointerdown", |moving, _| moving.hold()),
                listener(&element, "pointerleave", |moving, event| {
                    if event.pointer_type() == "touch" || !moving.gestures.hovered.get() {
                        return;
                    }
                    if moving.gestures.down.get() {
                        moving.gestures.left.set(true);
                    } else {
                        moving.end_hover();
                    }
                }),
            ];
            *self.gestures.hover.borrow_mut() = listeners;
        }
        if tap && self.gestures.tap.borrow().is_empty() {
            let weak = Rc::downgrade(self);
            let focus = Listener::with(&element, "focus", Listen::PASSIVE, move |_: Event| {
                if let Some(moving) = weak.upgrade() {
                    moving.take_keys();
                }
            });
            *self.gestures.tap.borrow_mut() = vec![listener(&element, "pointerdown", |moving, event| moving.press(event)), focus];
        }
    }

    fn gesture(self: &Rc<Self>, kind: Kind, active: bool) {
        if self.motion.borrow().of(kind).is_some() {
            self.state.set_active(self, kind, active, None);
        }
    }
    fn end_hover(self: &Rc<Self>) {
        self.gestures.hovered.set(false);
        self.gesture(Kind::Hover, false);
    }

    /// While the pointer is down leaving does not end the hover.
    fn hold(self: &Rc<Self>) {
        self.gestures.down.set(true);
        let up = |kind| {
            let weak = Rc::downgrade(self);
            Listener::with(&dom::window(), kind, Listen::PASSIVE, move |_: PointerEvent| {
                let Some(moving) = weak.upgrade() else { return };
                moving.gestures.down.set(false);
                let_go(&moving.gestures.held);
                if moving.gestures.left.replace(false) {
                    moving.end_hover();
                }
            })
        };
        let listeners = vec![up("pointerup"), up("pointercancel")];
        *self.gestures.held.borrow_mut() = listeners;
    }

    fn is_disabled(&self) -> bool {
        self.element().is_some_and(|element| element.dyn_ref::<HtmlButtonElement>().is_some_and(HtmlButtonElement::disabled))
    }

    fn press(self: &Rc<Self>, event: &PointerEvent) {
        if !is_primary(event) {
            return;
        }
        self.gestures.pressed.set(true);
        if !self.is_disabled() {
            self.gesture(Kind::Tap, true);
        }
        let up = |kind| {
            let weak = Rc::downgrade(self);
            let how = Listen { passive: Some(true), ..Listen::CAPTURE };
            Listener::with(&dom::window(), kind, how, move |event: PointerEvent| {
                let Some(moving) = weak.upgrade().filter(|_| is_primary(&event)) else { return };
                let_go(&moving.gestures.release);
                moving.gestures.pressed.set(false);
                if !moving.is_disabled() {
                    moving.gesture(Kind::Tap, false);
                }
            })
        };
        let listeners = vec![up("pointerup"), up("pointercancel")];
        *self.gestures.release.borrow_mut() = listeners;
    }

    /// Enter presses as the pointer does.
    fn take_keys(self: &Rc<Self>) {
        let Some(element) = self.element() else { return };
        let on = |kind: &'static str, run: fn(&Moving)| {
            let weak = Rc::downgrade(self);
            Listener::with(&element, kind, Listen::PASSIVE, move |event: Event| {
                let enter = event.dyn_ref::<web::KeyboardEvent>().is_none_or(|event| event.key() == "Enter");
                if let Some(moving) = weak.upgrade().filter(|_| enter) {
                    run(&moving);
                }
            })
        };
        let listeners = vec![
            on("keydown", |moving| {
                if !moving.gestures.key_down.get() && !moving.gestures.pressed.get() {
                    moving.gestures.key_down.set(true);
                    moving.fire("pointerdown");
                }
            }),
            on("keyup", |moving| {
                if moving.gestures.key_down.replace(false) {
                    moving.fire("pointerup");
                }
            }),
            on("blur", |moving| {
                let_go(&moving.gestures.keys);
                if moving.gestures.key_down.replace(false) {
                    moving.fire("pointercancel");
                }
            }),
        ];
        let_go(&self.gestures.keys);
        *self.gestures.keys.borrow_mut() = listeners;
    }

    fn fire(&self, kind: &str) {
        let options = web::PointerEventInit::new();
        options.set_is_primary(true);
        options.set_bubbles(true);
        if let (Some(element), Ok(event)) = (self.element(), PointerEvent::new_with_event_init_dict(kind, &options)) {
            let _ = element.dispatch_event(&event);
        }
    }
}
