// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useLayoutHeldUntilInput.ts

use crate::hooks::swipe_velocity::now;
use std::cell::{Cell, RefCell};
use view::prelude::*;
use view::web::{Element, Event, EventTarget};

const RECENT_INPUT_MS: f64 = 400.0;

/// Input inside this element does not let the layout go: `LAYOUT_HOLD_SCOPE.provide(Some(area.into()), ...)`.
pub static LAYOUT_HOLD_SCOPE: Context<Option<ElementRef>> = Context::new(|| None);

thread_local! {
    static LAST_INPUT_AT: Cell<f64> = const { Cell::new(f64::NEG_INFINITY) };
    static LAST_INPUT_TARGET: RefCell<Option<EventTarget>> = const { RefCell::new(None) };
    static LAST_KEY_DOWN_TARGET: RefCell<Option<EventTarget>> = const { RefCell::new(None) };
    static TRACKING: Cell<bool> = const { Cell::new(false) };
}

fn is_text_entry(event: &Event) -> bool {
    let of_field = |element: HtmlElement| {
        element.is_content_editable() || element.matches("input, textarea, select").unwrap_or(false)
    };
    event.has_type::<web::KeyboardEvent>()
        && event.target().and_then(|target| target.dyn_into().ok()).is_some_and(of_field)
}

fn track_input(event: Event) {
    if event.type_() == "keydown" {
        LAST_KEY_DOWN_TARGET.set(event.target());
    }
    if !is_text_entry(&event) {
        LAST_INPUT_AT.set(now());
        LAST_INPUT_TARGET.set(event.target());
    }
}

fn is_outside(scope: &Option<ElementRef>, target: Option<EventTarget>) -> bool {
    let scope: Option<Element> = scope.as_ref().and_then(ElementRef::get);
    let target: Option<web::Node> = target.and_then(|target| target.dyn_into().ok());
    !matches!((scope, target), (Some(scope), Some(target)) if scope.contains(Some(&target)))
}

fn use_layout_hold_scope() -> Option<ElementRef> {
    use_effect((), || {
        if !TRACKING.replace(true) {
            Listener::with(&dom::window(), "pointerdown", Listen::CAPTURE, track_input).forever();
            Listener::with(&dom::window(), "keydown", Listen::CAPTURE, track_input).forever();
        }
    });
    use_context(&LAYOUT_HOLD_SCOPE)
}

/// `frame` belongs to the component: what was asked for is still done when the effect runs again.
fn release_on_input_outside(
    scope: Option<ElementRef>,
    frame: Ref<Option<Frame>>,
    release: impl Fn() + Clone + 'static,
) -> Option<[Listener; 2]> {
    if now() - LAST_INPUT_AT.get() < RECENT_INPUT_MS && is_outside(&scope, LAST_INPUT_TARGET.with_borrow(Clone::clone)) {
        release();
        return None;
    }
    let listen = |kind| {
        let (scope, release) = (scope.clone(), release.clone());
        Listener::with(&dom::window(), kind, Listen::CAPTURE, move |event: Event| {
            let inside = |target| !is_outside(&scope, target);
            if is_text_entry(&event)
                || inside(event.target())
                || (event.type_() == "keyup" && inside(LAST_KEY_DOWN_TARGET.with_borrow(Clone::clone)))
            {
                return;
            }
            let release = release.clone();
            frame.set(Some(Frame::next(move |_| release())));
        })
    };
    Some([listen("click"), listen("keyup")])
}

fn cleanup(listeners: Option<[Listener; 2]>) -> impl FnOnce() {
    move || drop(listeners)
}

/// Something that comes or goes, such as a banner, waits for the next click or key,
/// so that nothing moves away under the pointer. Changes of what already shows are not held back.
pub fn use_layout_held_until_input<T: Clone + PartialEq + 'static>(value: Option<T>, immediate: bool) -> Option<T> {
    let scope = use_layout_hold_scope();
    let shown = use_state(|| value.clone());
    let latest = use_ref(|| None::<T>);
    let frame = use_ref(|| None::<Frame>);
    latest.set(value.clone());
    let now_shown = shown.get();
    let held = !immediate && value.is_none() != now_shown.is_none();
    use_effect((held, now_shown.clone(), value.clone(), scope.clone()), with!((value) move || {
        if !held {
            shown.set(value);
            return cleanup(None);
        }
        cleanup(release_on_input_outside(scope, frame, move || shown.set(latest.get())))
    }));
    if held { now_shown } else { value }
}

/// While `active`, the next click or key outside calls `clear`.
pub fn use_cleared_on_input(active: bool, clear: impl Fn() + 'static) {
    let scope = use_layout_hold_scope();
    let clear = use_latest(move |()| clear());
    let frame = use_ref(|| None::<Frame>);
    use_effect((active, scope.clone()), move || {
        cleanup(active.then(|| release_on_input_outside(scope, frame, move || clear.run())).flatten())
    });
}
