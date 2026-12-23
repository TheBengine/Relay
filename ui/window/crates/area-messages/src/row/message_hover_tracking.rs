// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageHoverTracking.ts

//! Which messages are under the pointer. While a list scrolls none is, whatever passes below the pointer.

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, PointerEvent};

const SCROLL_IDLE_MS: i32 = 150;

const CAPTURE: Listen = Listen { capture: true, passive: None, once: false };

type Told = Rc<dyn Fn(bool)>;

struct Target {
    id: u64,
    element: Element,
    told: Told,
}

#[derive(Default)]
struct Tracking {
    next_id: u64,
    targets: Vec<Target>,
    pointer: Option<(f32, f32)>,
    hovered: Vec<u64>,
    frame: Option<Frame>,
    listeners: Vec<Listener>,
    scroll_idle: Option<Timer>,
    suspended_by_scroll: bool,
}

thread_local! {
    static TRACKING: RefCell<Tracking> = RefCell::default();
}

fn with<R>(run: impl FnOnce(&mut Tracking) -> R) -> R {
    TRACKING.with_borrow_mut(run)
}

fn resolve_hovered_targets() -> Vec<u64> {
    let Some((x, y)) = with(|all| all.pointer) else { return Vec::new() };
    let mut node = dom::document().element_from_point(x, y);
    with(|all| {
        let mut found = Vec::new();
        while let Some(element) = node {
            found.extend(all.targets.iter().find(|target| target.element == element).map(|target| target.id));
            node = element.parent_element();
        }
        found
    })
}

fn set_hovered_targets(next: Vec<u64>) {
    let tell = with(|all| {
        let before = std::mem::replace(&mut all.hovered, next.clone());
        let told = |id: &u64| all.targets.iter().find(|target| target.id == *id).map(|target| target.told.clone());
        let gone = before.iter().filter(|id| !next.contains(id)).filter_map(told).map(|told| (told, false));
        let come = next.iter().filter(|id| !before.contains(id)).filter_map(told).map(|told| (told, true));
        gone.chain(come).collect::<Vec<_>>()
    });
    for (told, hovered) in tell {
        told(hovered);
    }
}

fn schedule_resolve() {
    with(|all| {
        if !all.suspended_by_scroll && all.frame.is_none() {
            all.frame = Some(Frame::next(|_| {
                // The frame that runs stays until it is over.
                let frame = with(|all| all.frame.take());
                set_hovered_targets(resolve_hovered_targets());
                view::queue_microtask(move || drop(frame));
            }));
        }
    });
}

fn resume_after_scroll() {
    let (timer, suspended) = with(|all| (all.scroll_idle.take(), std::mem::take(&mut all.suspended_by_scroll)));
    view::queue_microtask(move || drop(timer));
    if suspended {
        schedule_resolve();
    }
}

fn forget_pointer_position() {
    with(|all| {
        all.pointer = None;
        all.frame = None;
        all.scroll_idle = None;
        all.suspended_by_scroll = false;
    });
    set_hovered_targets(Vec::new());
}

fn note_pointer(event: &PointerEvent) -> bool {
    if event.pointer_type() == "touch" {
        return false;
    }
    let at = (dom::client_x(event) as f32, dom::client_y(event) as f32);
    with(|all| all.pointer = Some(at));
    true
}

fn handle_pointer_motion(event: PointerEvent) {
    if note_pointer(&event) {
        if with(|all| all.suspended_by_scroll) {
            resume_after_scroll();
        } else {
            schedule_resolve();
        }
    }
}

fn handle_scroll(_: web::Event) {
    with(|all| {
        all.suspended_by_scroll = true;
        all.frame = None;
    });
    set_hovered_targets(Vec::new());
    with(|all| all.scroll_idle = Some(Timer::after(SCROLL_IDLE_MS, resume_after_scroll)));
}

fn attach_global_listeners() {
    if with(|all| !all.listeners.is_empty()) {
        return;
    }
    let window = dom::window();
    let listeners = vec![
        Listener::with(&window, "pointermove", CAPTURE, handle_pointer_motion),
        Listener::with(&window, "pointerdown", CAPTURE, handle_pointer_motion),
        Listener::with(&window, "pointerover", CAPTURE, |event: PointerEvent| {
            if note_pointer(&event) {
                schedule_resolve();
            }
        }),
        Listener::with(&window, "pointerout", CAPTURE, |event: PointerEvent| {
            if event.pointer_type() != "touch" && event.related_target().is_none() {
                forget_pointer_position();
            }
        }),
        Listener::with(&window, "scroll", CAPTURE, handle_scroll),
        Listener::new(&window, "resize", |_: web::Event| schedule_resolve()),
        Listener::new(&window, "blur", |_: web::Event| forget_pointer_position()),
    ];
    with(|all| all.listeners = listeners);
}

/// Tells `listener` when the pointer comes and goes, until what it returns is run.
pub fn register_message_hover_target(element: &HtmlElement, listener: impl Fn(bool) + 'static) -> impl FnOnce() {
    let told: Told = Rc::new(listener);
    let id = with(|all| {
        all.next_id += 1;
        all.targets.push(Target { id: all.next_id, element: element.clone().into(), told: told.clone() });
        all.next_id
    });
    attach_global_listeners();
    schedule_resolve();
    move || {
        let (was_hovered, any_left) = with(|all| {
            all.targets.retain(|target| target.id != id);
            let was_hovered = all.hovered.contains(&id);
            all.hovered.retain(|hovered| *hovered != id);
            (was_hovered, !all.targets.is_empty())
        });
        if was_hovered {
            told(false);
        }
        if any_left {
            schedule_resolve();
            return;
        }
        let gone = with(|all| {
            all.suspended_by_scroll = false;
            all.hovered.clear();
            (std::mem::take(&mut all.listeners), all.scroll_idle.take(), all.frame.take())
        });
        view::queue_microtask(move || drop(gone));
    }
}

pub fn resolve_message_hover_targets_now() {
    if with(|all| all.suspended_by_scroll) {
        return;
    }
    let frame = with(|all| all.frame.take());
    drop(frame);
    set_hovered_targets(resolve_hovered_targets());
}
