// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/PointerActivationFocus.ts

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

thread_local! {
    static ACTIVATED: RefCell<Option<HtmlElement>> = const { RefCell::new(None) };
}

/// The button the pointer is on.
pub fn activatable_focus_target(target: Option<web::EventTarget>) -> Option<HtmlElement> {
    // Not `dyn_into`: an element of another window is no `Element` of this one.
    let node: web::Node = target.filter(|target| js_sys::Reflect::has(target, &"ownerDocument".into()) == Ok(true))?.unchecked_into();
    if node.node_type() != web::Node::ELEMENT_NODE {
        return None;
    }
    let button = node.unchecked_ref::<web::Element>().closest("button, [role=\"button\"]").ok().flatten()?;
    (button.namespace_uri().as_deref() == Some("http://www.w3.org/1999/xhtml")).then(|| button.unchecked_into())
}

pub fn record_pointer_activation_focus_target(target: Option<HtmlElement>) {
    ACTIVATED.set(target);
}

/// Whether focus goes back to `target` when what it opened closes: not when it was opened with the mouse.
pub fn should_restore_focus_to(target: Option<&HtmlElement>, keyboard_mode: bool) -> bool {
    let Some(target) = target else { return false };
    keyboard_mode
        || !ACTIVATED.with_borrow(|activated| {
            activated.as_ref().is_some_and(|activated| {
                target == activated || target.contains(Some(activated)) || activated.contains(Some(target))
            })
        })
}

/// Buttons lose the focus again after a mouse click. Until the guard is dropped.
pub fn defocus_on_focus_target_click(window: &web::Window) -> impl view::IntoCleanup {
    let frame = Rc::new(RefCell::new(None::<Frame>));
    let clicked = Listener::with(window, "click", Listen::CAPTURE, {
        let frame = frame.clone();
        let document = window.document();
        move |event: web::MouseEvent| {
            if event.detail() == 0 {
                return;
            }
            let Some(button) = activatable_focus_target(event.target()) else { return };
            record_pointer_activation_focus_target(Some(button.clone()));
            let is_active = with!((document) move |button: &HtmlElement| {
                document.as_ref().and_then(|document| document.active_element()).as_ref() == Some(button.as_ref())
            });
            if is_active(&button) {
                *frame.borrow_mut() = Some(Frame::next(move |_| {
                    if is_active(&button) {
                        let _ = button.blur();
                    }
                }));
            }
        }
    });
    move || {
        drop(clicked);
        frame.take();
    }
}
