// SPDX-License-Identifier: AGPL-3.0-or-later
// After @floating-ui/dom: autoUpdate

use super::elements::*;
use super::geometry::Rect;
use crate::utils::later;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;
use view::web::{Element, EventTarget};
use view::{IntersectionWatch, IntoCleanup};

/// When to look again whether the place still is right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AutoUpdate {
    pub ancestor_scroll: bool,
    pub ancestor_resize: bool,
    pub element_resize: bool,
    /// When the reference moves for any other reason.
    pub layout_shift: bool,
    /// In every frame, for a reference that is moved by an animation.
    pub animation_frame: bool,
}
impl Default for AutoUpdate {
    fn default() -> Self {
        Self { ancestor_scroll: true, ancestor_resize: true, element_resize: true, layout_shift: true, animation_frame: false }
    }
}

/// Dropping it ends the watching.
#[must_use = "watching ends when this is dropped"]
pub struct Updating {
    _listeners: Vec<Listener>,
    mover: Option<Rc<Mover>>,
    resizes: Option<Rc<Resizes>>,
    _each_frame: Option<Frame>,
}
impl IntoCleanup for Updating {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(move || drop(self))
    }
}
impl Drop for Updating {
    fn drop(&mut self) {
        if let Some(mover) = self.mover.take() {
            mover.stop();
        }
        if let Some(resizes) = self.resizes.take() {
            later(resizes.watch.take());
            resizes.again.take();
        }
        // The end may come from one of their own calls.
        later((std::mem::take(&mut self._listeners), self._each_frame.take()));
    }
}

/// `autoUpdate(reference, floating, update, options)`: calls `update` now and whenever something moves.
pub fn auto_update(
    reference: &Reference,
    floating: Option<&Element>,
    how: AutoUpdate,
    update: impl Fn() + 'static,
) -> Updating {
    let update: Rc<dyn Fn()> = Rc::new(update);
    let element = reference.element().cloned();
    let mut ancestors: Vec<EventTarget> = Vec::new();
    if how.ancestor_scroll || how.ancestor_resize {
        for of in [element.as_ref(), floating].into_iter().flatten() {
            for ancestor in overflow_ancestors(of) {
                if !ancestors.contains(&ancestor) {
                    ancestors.push(ancestor);
                }
            }
        }
    }
    let mut listeners = Vec::new();
    for ancestor in &ancestors {
        for (kind, wanted) in [("scroll", how.ancestor_scroll), ("resize", how.ancestor_resize)] {
            if wanted {
                listeners.push(Listener::new(ancestor, kind, with!((update) move |_: web::Event| update())));
            }
        }
    }
    let mover = element.as_ref().filter(|_| how.layout_shift).map(|element| Mover::new(element, how.ancestor_resize, &update));
    let resizes = how.element_resize.then(|| Resizes::new(element.as_ref(), floating, !how.animation_frame, &update));
    let each_frame = how.animation_frame.then(|| {
        let (known, reference, update) = (Cell::new(reference.rect()), reference.clone(), update.clone());
        Frame::each(move |_| {
            let rect = reference.rect();
            if known.replace(rect) != rect {
                update();
            }
            true
        })
    });
    update();
    Updating { _listeners: listeners, mover, resizes, _each_frame: each_frame }
}

struct Resizes {
    watch: RefCell<Option<ResizeWatch>>,
    again: RefCell<Option<Frame>>,
}

impl Resizes {
    fn new(reference: Option<&Element>, floating: Option<&Element>, watch_reference: bool, update: &Rc<dyn Fn()>) -> Rc<Self> {
        let resizes = Rc::new(Self { watch: RefCell::default(), again: RefCell::default() });
        let watched: Vec<&Element> = [reference.filter(|_| watch_reference), floating].into_iter().flatten().collect();
        let (weak, reference, floating, update) = (Rc::downgrade(&resizes), reference.cloned(), floating.cloned(), update.clone());
        let watch = ResizeWatch::new(&watched, move |entries| {
            let first = entries.first().map(|entry| entry.target());
            if first.is_some() && first == reference {
                if let (Some(resizes), Some(floating)) = (weak.upgrade(), &floating) {
                    resizes.pause(floating);
                }
            }
            update();
        });
        *resizes.watch.borrow_mut() = Some(watch);
        resizes
    }

    fn observer(&self) -> Option<web::ResizeObserver> {
        self.watch.borrow().as_ref().map(|watch| watch.observer().clone())
    }

    /// A size taken from the reference must not call for the next update.
    fn pause(self: &Rc<Self>, floating: &Element) {
        let Some(observer) = self.observer() else { return };
        observer.unobserve(floating);
        let (weak, floating) = (Rc::downgrade(self), floating.clone());
        self.again.replace(Some(Frame::next(move |_| {
            if let Some(observer) = weak.upgrade().and_then(|resizes| resizes.observer()) {
                observer.observe(&floating);
            }
        })));
    }
}

/// Learns that an element moved from an intersection observer whose root is
/// cut down to exactly where the element was. https://samthor.au/2021/observing-dom/
struct Mover {
    element: Element,
    root: Option<Element>,
    update: Rc<dyn Fn()>,
    watch: RefCell<Option<IntersectionWatch>>,
    timer: RefCell<Option<Timer>>,
    resize: RefCell<Option<Listener>>,
    stopped: Cell<bool>,
}

impl Mover {
    fn new(element: &Element, ancestor_resize: bool, update: &Rc<dyn Fn()>) -> Rc<Self> {
        let mover = Rc::new(Self {
            element: element.clone(),
            root: root_of(&document_of(element)),
            update: update.clone(),
            watch: RefCell::default(),
            timer: RefCell::default(),
            resize: RefCell::default(),
            stopped: Cell::new(false),
        });
        let weak = Rc::downgrade(&mover);
        // Where resizing already updates, only the observer has to be made anew.
        *mover.resize.borrow_mut() = Some(Listener::new(&window_of(element), "resize", move |_: web::Event| {
            if let Some(mover) = weak.upgrade() {
                mover.refresh(ancestor_resize, 1.0);
            }
        }));
        mover.refresh(true, 1.0);
        mover
    }

    fn clear(&self) {
        let old = (self.watch.take(), self.timer.take());
        if let Some(watch) = &old.0 {
            watch.observer().disconnect();
        }
        if old.0.is_some() || old.1.is_some() {
            later(old);
        }
    }

    fn stop(&self) {
        self.stopped.set(true);
        self.clear();
        later(self.resize.take());
    }

    fn rect(&self) -> Rect {
        self.element.get_bounding_client_rect().into()
    }

    fn refresh(self: &Rc<Self>, skip: bool, threshold: f64) {
        self.clear();
        let rect = self.rect();
        if !skip {
            (self.update)();
        }
        let Some(root) = &self.root else { return };
        if self.stopped.get() || rect.width == 0.0 || rect.height == 0.0 {
            return;
        }
        let right = f64::from(root.client_width()) - rect.right();
        let bottom = f64::from(root.client_height()) - rect.bottom();
        let margin = [rect.y, right, bottom, rect.x].map(|inset| format!("{}px", -inset.floor())).join(" ");
        let options = web::IntersectionObserverInit::new();
        options.set_root_margin(&margin);
        let within = threshold.clamp(0.0, 1.0);
        options.set_threshold(&(if within == 0.0 { 1.0 } else { within }).into());
        // The document as root also works inside frames.
        let _ = js_sys::Reflect::set(&options, &"root".into(), &document_of(&self.element));
        let (weak, first) = (Rc::downgrade(self), Cell::new(true));
        let watch = IntersectionWatch::new(&[&self.element], &options, move |entries| {
            if let (Some(mover), Some(entry)) = (Weak::upgrade(&weak), entries.first()) {
                mover.seen(entry.intersection_ratio(), threshold, rect, &first);
            }
        });
        *self.watch.borrow_mut() = Some(watch);
    }

    fn seen(self: &Rc<Self>, ratio: f64, threshold: f64, was: Rect, first: &Cell<bool>) {
        if self.stopped.get() {
            return;
        }
        // The entry is a snapshot; the element may have moved since.
        if self.rect() != was {
            return self.refresh(false, 1.0);
        }
        if ratio != threshold {
            if !first.get() {
                return self.refresh(false, 1.0);
            }
            if ratio == 0.0 {
                // Clipped where it stands: look again now and then only.
                let weak = Rc::downgrade(self);
                let timer = Timer::after(1000, move || {
                    if let Some(mover) = weak.upgrade() {
                        mover.refresh(false, 1e-7);
                    }
                });
                later(self.timer.replace(Some(timer)));
            } else {
                self.refresh(false, ratio);
            }
        }
        first.set(false);
    }
}
