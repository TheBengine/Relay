// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/floating-ui-react/hooks/useDismiss, for the mouse and pen; touch comes as `mousedown`

use super::state::MenuRef;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::prelude::Closure;

/// A root ignores presses for this long: the one that opened it may still be going on.
const GRACE_MS: i32 = 500;

/// Whether the press began in the menu, seen through the tree of components.
#[derive(Default)]
pub struct Inside {
    pressed: Rc<Cell<bool>>,
    reset: RefCell<Option<Timer>>,
}
impl Inside {
    pub fn mark(&self) {
        self.pressed.set(true);
        let pressed = self.pressed.clone();
        self.reset.replace(Some(Timer::after(0, move || pressed.set(false))));
    }
    fn take(&self) -> bool {
        self.pressed.replace(false)
    }
}

/// Runs `then` once when the event has reached its target, after what the page itself catches on the way in.
fn at_target(event: &web::Event, then: impl FnOnce(web::Event) + 'static) {
    let Some(target) = event.target() else { return };
    let run = Closure::once_into_js(move |event: web::Event| rx::batch(|| then(event)));
    let options = web::AddEventListenerOptions::new();
    options.set_once(true);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
        &event.type_(),
        run.unchecked_ref(),
        &options,
    );
}

/// On a scrollbar rather than on the thing itself.
fn is_on_scrollbar(target: &HtmlElement, event: &web::MouseEvent) -> bool {
    let Ok(Some(style)) = dom::window().get_computed_style(target) else { return false };
    let scrolls = |name| style.get_property_value(name).is_ok_and(|value| value.contains("auto") || value.contains("scroll"));
    let is_page = matches!(target.tag_name().as_str(), "HTML" | "BODY");
    let across = (is_page || scrolls("overflow-x")) && target.client_width() > 0 && target.scroll_width() > target.client_width();
    let down = (is_page || scrolls("overflow-y")) && target.client_height() > 0 && target.scroll_height() > target.client_height();
    let on_down = if style.get_property_value("direction").as_deref() == Ok("rtl") {
        event.offset_x() <= target.offset_width() - target.client_width()
    } else {
        event.offset_x() > target.client_width()
    };
    (down && on_down) || (across && event.offset_y() > target.client_height())
}

/// Things that came to the page after the menu, such as a message at the edge, do not close it.
fn came_later(target: &HtmlElement, positioner: &HtmlElement) -> bool {
    let body = dom::body();
    if target.contains(Some(positioner)) {
        return false;
    }
    let mut root: web::Element = target.clone().into();
    while let Some(parent) = root.parent_element().filter(|parent| *parent != *body) {
        root = parent;
    }
    let Ok(markers) = dom::document().query_selector_all("[data-base-ui-inert]") else { return false };
    markers.length() > 0 && !(0..markers.length()).any(|n| root.contains(markers.get(n).as_ref()))
}

fn pressed(menu: &MenuRef, inside: &Inside, event: &web::Event) {
    if inside.take() || !menu.is_open() {
        return;
    }
    let target = event.target().and_then(|target| target.dyn_into::<HtmlElement>().ok());
    let Some(positioner) = menu.positioner.borrow().clone() else { return };
    if let Some(target) = &target {
        let own = |menu: &MenuRef| menu.holds(Some(target));
        let on_trigger = menu.trigger.borrow().as_ref().is_some_and(|trigger| trigger.contains(Some(target)));
        if on_trigger
            || came_later(target, &positioner)
            || is_on_scrollbar(target, event.unchecked_ref())
            || own(menu)
            || menu.open_submenus().iter().any(own)
        {
            return;
        }
    }
    menu.close();
}

/// Closes the menu when something else is pressed. Until the answer is dropped.
pub fn close_on_outside_press(menu: &MenuRef, inside: Rc<Inside>) -> impl view::IntoCleanup + use<> {
    let ready = Rc::new(Cell::new(menu.parent.is_some()));
    let grace = (!ready.get()).then(|| Timer::after(GRACE_MS, with!((ready) move || ready.set(true))));
    let listen = |kind| {
        let (menu, inside, ready) = (menu.clone(), inside.clone(), ready.clone());
        Listener::with(&dom::document(), kind, Listen::CAPTURE, move |event: web::Event| {
            let (menu, inside, ready) = (menu.clone(), inside.clone(), ready.clone());
            at_target(&event, move |event| {
                let touch = event.dyn_ref::<web::PointerEvent>().is_some_and(|event| event.pointer_type() == "touch");
                if ready.get() && !touch {
                    pressed(&menu, &inside, &event);
                }
            });
        })
    };
    (grace, listen("pointerdown"), listen("mousedown"))
}
