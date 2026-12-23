// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/SharedResizeObserver.ts and SharedIntersectionObserver.ts

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, IntersectionObserverEntry, ResizeObserverEntry};
use view::{IntersectionWatch, IntoCleanup};

type Told<E> = Vec<(u64, Rc<dyn Fn(&E)>)>;

/// Who wants to know what about which element.
struct Watchers<E> {
    /// Element to its place in `all`; a JavaScript map, as elements have no hash here.
    places: js_sys::Map,
    all: std::collections::HashMap<u32, Told<E>>,
    next: u32,
}

impl<E> Default for Watchers<E> {
    fn default() -> Self {
        Self { places: js_sys::Map::new(), all: Default::default(), next: 0 }
    }
}

impl<E> Watchers<E> {
    fn place(&self, element: &Element) -> Option<u32> {
        self.places.get(element).as_f64().map(|place| place as u32)
    }
    fn told(&self, element: &Element) -> Vec<u64> {
        let told = self.place(element).and_then(|place| self.all.get(&place));
        told.map_or(Vec::new(), |told| told.iter().map(|(id, _)| *id).collect())
    }
    fn find(&self, element: &Element, id: u64) -> Option<Rc<dyn Fn(&E)>> {
        let told = self.all.get(&self.place(element)?)?;
        told.iter().find(|(known, _)| *known == id).map(|(_, run)| run.clone())
    }
    /// Answers whether the element is new.
    fn add(&mut self, element: &Element, id: u64, run: Rc<dyn Fn(&E)>) -> bool {
        let known = self.place(element);
        let place = known.unwrap_or_else(|| {
            self.next = self.next.wrapping_add(1);
            self.places.set(element, &self.next.into());
            self.next
        });
        self.all.entry(place).or_default().push((id, run));
        known.is_none()
    }
    /// Answers whether nobody watches the element any more.
    fn remove(&mut self, element: &Element, id: u64) -> bool {
        let Some(place) = self.place(element) else { return false };
        let Some(told) = self.all.get_mut(&place) else { return false };
        told.retain(|(known, _)| *known != id);
        if !told.is_empty() {
            return false;
        }
        self.all.remove(&place);
        self.places.delete(element);
        true
    }
}

/// Tells everyone; those who went away meanwhile are left out.
fn tell<E>(watchers: &RefCell<Watchers<E>>, element: &Element, entry: &E) {
    let told = watchers.borrow().told(element);
    for id in told {
        let run = watchers.borrow().find(element, id);
        if let Some(run) = run {
            run(entry);
        }
    }
}

fn next_id() -> u64 {
    thread_local!(static NEXT: Cell<u64> = const { Cell::new(0) });
    NEXT.with(|next| next.replace(next.get() + 1))
}

/// Watching ends when this is dropped; an effect can answer it.
#[must_use = "watching ends when this is dropped"]
pub struct Observed(Option<Box<dyn FnOnce()>>);

impl Drop for Observed {
    fn drop(&mut self) {
        if let Some(end) = self.0.take() {
            end();
        }
    }
}
impl IntoCleanup for Observed {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(move || drop(self))
    }
}

struct Sizes {
    watchers: RefCell<Watchers<ResizeObserverEntry>>,
    observer: ResizeWatch,
}

thread_local! {
    static SIZES: Sizes = Sizes {
        watchers: RefCell::default(),
        observer: ResizeWatch::new(&[], |entries| {
            SIZES.with(|sizes| entries.iter().for_each(|entry| tell(&sizes.watchers, &entry.target(), entry)));
        }),
    };
    static SIGHTS: RefCell<Vec<Rc<Sight>>> = const { RefCell::new(Vec::new()) };
}

/// One `ResizeObserver` for everybody. `run` is called at the start only for the first who watches an element.
pub fn observe_resize(element: &Element, run: impl Fn(&ResizeObserverEntry) + 'static) -> Observed {
    let id = next_id();
    SIZES.with(|sizes| {
        if sizes.watchers.borrow_mut().add(element, id, Rc::new(run)) {
            sizes.observer.observer().observe(element);
        }
    });
    let element = element.clone();
    Observed(Some(Box::new(move || {
        let _ = SIZES.try_with(|sizes| {
            if sizes.watchers.borrow_mut().remove(&element, id) {
                sizes.observer.observer().unobserve(&element);
            }
        });
    })))
}

/// `IntersectionObserver`'s options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObserverOptions {
    /// The window with `None`.
    pub root: Option<Element>,
    /// `0px` when empty.
    pub root_margin: Str,
    /// `[0]` when empty.
    pub threshold: Vec<f64>,
}

struct Sight {
    options: ObserverOptions,
    watchers: RefCell<Watchers<IntersectionObserverEntry>>,
    observer: RefCell<Option<IntersectionWatch>>,
}

fn sight(options: ObserverOptions) -> Rc<Sight> {
    if let Some(known) = SIGHTS.with_borrow(|all| all.iter().find(|sight| sight.options == options).cloned()) {
        return known;
    }
    let init = web::IntersectionObserverInit::new();
    init.set_root(options.root.as_ref());
    if !options.root_margin.is_empty() {
        init.set_root_margin(&options.root_margin);
    }
    if !options.threshold.is_empty() {
        let all: js_sys::Array = options.threshold.iter().copied().map(JsValue::from).collect();
        init.set_threshold(&all);
    }
    let sight = Rc::new(Sight { options, watchers: RefCell::default(), observer: RefCell::new(None) });
    let weak = Rc::downgrade(&sight);
    sight.observer.replace(Some(IntersectionWatch::new(&[], &init, move |entries| {
        if let Some(sight) = weak.upgrade() {
            entries.iter().for_each(|entry| tell(&sight.watchers, &entry.target(), entry));
        }
    })));
    SIGHTS.with_borrow_mut(|all| all.push(sight.clone()));
    sight
}

/// One `IntersectionObserver` for everybody with the same options.
pub fn observe_intersection(
    element: &Element,
    options: ObserverOptions,
    run: impl Fn(&IntersectionObserverEntry) + 'static,
) -> Observed {
    let id = next_id();
    let sight = sight(options);
    if sight.watchers.borrow_mut().add(element, id, Rc::new(run)) {
        if let Some(watch) = &*sight.observer.borrow() {
            watch.observer().observe(element);
        }
    }
    let element = element.clone();
    Observed(Some(Box::new(move || {
        if !sight.watchers.borrow_mut().remove(&element, id) {
            return;
        }
        if let Some(watch) = &*sight.observer.borrow() {
            watch.observer().unobserve(&element);
        }
        if sight.watchers.borrow().all.is_empty() {
            let _ = SIGHTS.try_with(|all| all.borrow_mut().retain(|known| !Rc::ptr_eq(known, &sight)));
            // Perhaps from inside its own call.
            let watch = sight.observer.take();
            crate::utils::later(watch);
        }
    })))
}
