// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/WindowFocusInteractionGuard.ts
//
// The click that brings the window to the front does not also open tooltips
// and hover controls.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, Window};

pub const WINDOW_FOCUSED_CLASS: &str = "window-focused";
pub const WINDOW_FOCUS_ACTIVATION_GUARD_CLASS: &str = "window-focus-activation-guard";
pub const UNFOCUSED_FULLY_INTERACTIVE_CLASS: &str = "unfocused-fully-interactive";
pub const WINDOW_HOVER_CONTROLS_CHANGE_EVENT: &str = "fluxer-window-hover-controls-change";
const GUARD_TIMEOUT_MS: i32 = 250;
const RELEASE_CLEAR_DELAY_MS: i32 = 50;
const MAX_GUARD_TIMEOUT_MS: i32 = 5000;

fn root() -> Element {
    dom::document().document_element().expect("a page has a root")
}
fn is_guarded(root: &Element) -> bool {
    root.class_list().contains(WINDOW_FOCUS_ACTIVATION_GUARD_CLASS)
}

pub fn is_unfocused_fully_interactive() -> bool {
    root().class_list().contains(UNFOCUSED_FULLY_INTERACTIVE_CLASS)
}

pub fn can_use_window_focused_hover_controls() -> bool {
    can_use(&root())
}
/// `canUseWindowFocusedHoverControls(root)`: of any window's root element.
pub fn can_use(root: &Element) -> bool {
    let classes = root.class_list();
    (classes.contains(UNFOCUSED_FULLY_INTERACTIVE_CLASS) || classes.contains(WINDOW_FOCUSED_CLASS)) && !is_guarded(root)
}

pub fn on_window_hover_controls_change(run: impl Fn() + 'static) -> Listener {
    on_window_hover_controls_change_in(&dom::window(), run)
}

pub fn on_window_hover_controls_change_in(window: &Window, run: impl Fn() + 'static) -> Listener {
    Listener::new(window, WINDOW_HOVER_CONTROLS_CHANGE_EVENT, move |_: web::Event| run())
}

/// Follows the focus of a window. Dropping it stops.
pub struct WindowFocusInteractionGuard {
    guard: Rc<Guard>,
    _listeners: Vec<Listener>,
    _classes: view::MutationWatch,
}

struct Guard {
    root: Element,
    window: Window,
    focused: Cell<bool>,
    was_blurred: Cell<bool>,
    pointer_in_progress: Cell<bool>,
    last_enabled: Cell<bool>,
    fallback: RefCell<Option<Timer>>,
    release: RefCell<Option<Timer>>,
    longest: RefCell<Option<Timer>>,
}

impl Guard {
    fn notify(&self) {
        let enabled = can_use(&self.root);
        if self.last_enabled.replace(enabled) != enabled {
            if let Ok(event) = web::Event::new(WINDOW_HOVER_CONTROLS_CHANGE_EVENT) {
                let _ = self.window.dispatch_event(&event);
            }
        }
    }

    fn clear(&self) {
        // Their own calls end up here: the timers are let go only afterwards.
        let old = (self.fallback.take(), self.release.take(), self.longest.take());
        if old.0.is_some() || old.1.is_some() || old.2.is_some() {
            view::queue_microtask(move || drop(old));
        }
        self.pointer_in_progress.set(false);
        let _ = self.root.class_list().remove_1(WINDOW_FOCUS_ACTIVATION_GUARD_CLASS);
        self.notify();
    }

    fn begin(self: &Rc<Self>, pointer_in_progress: bool) {
        self.release.take();
        if pointer_in_progress {
            self.pointer_in_progress.set(true);
        }
        let _ = self.root.class_list().add_1(WINDOW_FOCUS_ACTIVATION_GUARD_CLASS);
        self.notify();
        let guard = Rc::downgrade(self);
        self.fallback.replace(Some(Timer::after(GUARD_TIMEOUT_MS, move || {
            if let Some(guard) = guard.upgrade().filter(|guard| !guard.pointer_in_progress.get()) {
                guard.clear();
            }
        })));
        if self.longest.borrow().is_none() {
            let guard = Rc::downgrade(self);
            self.longest.replace(Some(Timer::after(MAX_GUARD_TIMEOUT_MS, move || {
                if let Some(guard) = guard.upgrade() {
                    guard.clear();
                }
            })));
        }
    }

    fn pointer_down(self: &Rc<Self>) {
        if self.was_blurred.get() || !self.focused.get() || is_guarded(&self.root) {
            self.begin(true);
        }
    }

    fn pointer_up(self: &Rc<Self>) {
        if !is_guarded(&self.root) {
            return;
        }
        self.pointer_in_progress.set(false);
        self.fallback.take();
        let guard = Rc::downgrade(self);
        self.release.replace(Some(Timer::after(RELEASE_CLEAR_DELAY_MS, move || {
            if let Some(guard) = guard.upgrade() {
                guard.clear();
            }
        })));
    }
}

impl WindowFocusInteractionGuard {
    pub fn new(window: &Window) -> Self {
        let root = window.document().and_then(|document| document.document_element()).unwrap_or_else(root);
        let focused = root.class_list().contains(WINDOW_FOCUSED_CLASS);
        Self::with_focus(window, focused)
    }

    /// `initiallyFocused`, where the class does not say it yet.
    pub fn with_focus(window: &Window, focused: bool) -> Self {
        let root = window.document().and_then(|document| document.document_element()).unwrap_or_else(root);
        let guard = Rc::new(Guard {
            window: window.clone(),
            focused: Cell::new(focused),
            was_blurred: Cell::new(!focused),
            pointer_in_progress: Cell::new(false),
            last_enabled: Cell::new(can_use(&root)),
            fallback: RefCell::default(),
            release: RefCell::default(),
            longest: RefCell::default(),
            root,
        });
        let listen = |kind, run: fn(&Rc<Guard>)| {
            Listener::with(window, kind, Listen::CAPTURE, with!((guard) move |_: web::Event| run(&guard)))
        };
        let listeners = vec![
            listen("pointerdown", Guard::pointer_down),
            listen("mousedown", Guard::pointer_down),
            listen("pointerup", Guard::pointer_up),
            listen("mouseup", Guard::pointer_up),
            listen("pointercancel", Guard::pointer_up),
            listen("click", Guard::pointer_up),
        ];
        let options = web::MutationObserverInit::new();
        options.set_attributes(true);
        options.set_attribute_filter(&js_sys::Array::of1(&"class".into()));
        let classes = view::MutationWatch::new(&guard.root, &options, with!((guard) move |_| guard.notify()));
        Self { guard, _listeners: listeners, _classes: classes }
    }

    pub fn set_focused(&self, focused: bool) {
        let guard = &self.guard;
        guard.focused.set(focused);
        let classes = guard.root.class_list();
        if !focused {
            let _ = classes.remove_1(WINDOW_FOCUSED_CLASS);
            guard.notify();
            guard.was_blurred.set(true);
            guard.clear();
            return;
        }
        let guards = guard.was_blurred.get();
        if guards {
            let _ = classes.add_1(WINDOW_FOCUS_ACTIVATION_GUARD_CLASS);
        }
        let _ = classes.add_1(WINDOW_FOCUSED_CLASS);
        guard.notify();
        if guards {
            guard.begin(false);
        }
        guard.was_blurred.set(false);
    }
}
impl Drop for WindowFocusInteractionGuard {
    fn drop(&mut self) {
        let _ = self.guard.root.class_list().remove_1(WINDOW_FOCUSED_CLASS);
        self.guard.clear();
    }
}

/// Moving pictures stand still while the window is hidden or not in front.
pub fn get_animated_media_playback_allowed() -> bool {
    let document = dom::document();
    !document.hidden() && (document.has_focus().unwrap_or(true) || is_unfocused_fully_interactive())
}
