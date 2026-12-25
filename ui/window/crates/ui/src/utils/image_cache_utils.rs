// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ImageCacheUtils.ts
//
// Which pictures have loaded, which failed, and when to try those again.

use super::attachment_url_signature::attachment_url_expires_at;
use super::image_recovery_queue as recovery;
use super::image_retention::retain_image;
use super::lru::Lru;
use js_sys::Date;
use rustc_hash::FxHashSet;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{HtmlImageElement, Url};

const MAX_CACHE_ENTRIES: usize = 1000;
const MAX_IMAGE_SOURCE_LENGTH: usize = 16 * 1024;
const MAX_PENDING_IMAGE_CALLBACKS_PER_LOAD: usize = 256;
/// Relay ends a load that stands still. A large picture takes minutes on a slow connection.
const IMAGE_LOAD_TIMEOUT_MS: i32 = 660_000;
const IMAGE_RETRY_ATTEMPT_LIMIT: u32 = 2;
pub(super) const IMAGE_RETRY_INITIAL_DELAY_MS: f64 = 1000.0;
const IMAGE_RETRY_MAX_DELAY_MS: f64 = IMAGE_RETRY_INITIAL_DELAY_MS * 10.0;
const IMAGE_FAILURE_INITIAL_COOLDOWN_MS: f64 = 2000.0;
const IMAGE_FAILURE_COOLDOWN_MS: f64 = 60_000.0;

/// Calls it off; an effect may answer it as it is. Dropping it changes nothing.
pub type CallOff = Box<dyn FnOnce()>;
type Told = Rc<dyn Fn()>;

#[derive(Clone)]
struct Subscriber {
    on_load: Told,
    on_error: Told,
}

struct Loading {
    _image: HtmlImageElement,
    _listeners: [Listener; 2],
}

/// What is waited for before the next try.
enum Waiting {
    Timer { _timer: Timer },
    Online { _listener: Listener },
}

pub(super) struct Entry {
    src: Str,
    loaded: Cell<bool>,
    size: Cell<(u32, u32)>,
    loading: RefCell<Option<Loading>>,
    load_timeout: RefCell<Option<Timer>>,
    waiting: RefCell<Option<Waiting>>,
    subscribers: RefCell<Vec<Rc<Subscriber>>>,
    failed_attempts: Cell<u32>,
    failed_cycles: Cell<i32>,
    retry_delay_ms: Cell<f64>,
    pub(super) failed_until: Cell<f64>,
    retry_on_settle: Cell<bool>,
}

thread_local! {
    static CACHE: RefCell<Lru<Rc<Entry>>> = RefCell::new(Lru::new(MAX_CACHE_ENTRIES, u64::MAX));
}

fn accepts(src: &str) -> bool {
    !src.is_empty() && src.len() <= MAX_IMAGE_SOURCE_LENGTH
}
fn get(src: &str) -> Option<Rc<Entry>> {
    CACHE.with(|cache| cache.borrow_mut().get(src))
}
pub(super) fn peek(src: &str) -> Option<Rc<Entry>> {
    CACHE.with(|cache| cache.borrow().peek(src))
}
fn get_or_create(src: &str) -> Rc<Entry> {
    get(src).unwrap_or_else(|| {
        let entry = Rc::new(Entry::new(src));
        let gone = CACHE.with(|cache| cache.borrow_mut().insert(entry.src.clone(), entry.clone(), 0));
        gone.iter().for_each(|entry| entry.abandon());
        entry
    })
}

fn is_loaded(image: &HtmlImageElement) -> bool {
    image.complete() && image.natural_width() > 0
}

fn has_source(image: &HtmlImageElement, src: &str) -> bool {
    let current = image.current_src();
    if !current.is_empty() {
        let base = image.base_uri().ok().flatten().unwrap_or_default();
        return Url::new_with_base(src, &base).map_or(current == src, |url| url.href() == current);
    }
    image.get_attribute("src").as_deref() == Some(src) || image.src() == src
}

impl Entry {
    fn new(src: &str) -> Self {
        Self {
            src: src.to_owned().into(),
            loaded: Cell::new(false),
            size: Cell::default(),
            loading: RefCell::default(),
            load_timeout: RefCell::default(),
            waiting: RefCell::default(),
            subscribers: RefCell::default(),
            failed_attempts: Cell::new(0),
            failed_cycles: Cell::new(0),
            retry_delay_ms: Cell::new(IMAGE_RETRY_INITIAL_DELAY_MS),
            failed_until: Cell::new(0.0),
            retry_on_settle: Cell::new(false),
        }
    }

    fn owns_its_place(self: &Rc<Self>) -> bool {
        peek(&self.src).is_some_and(|entry| Rc::ptr_eq(&entry, self))
    }
    pub(super) fn is_cooling_down(&self) -> bool {
        self.failed_until.get() > Date::now()
    }
    pub(super) fn is_load_in_flight(&self) -> bool {
        self.loading.borrow().is_some() || self.waiting.borrow().is_some()
    }

    /// Timers and listeners are let go in calls of their own, so only after those.
    fn clear_retry(&self) {
        let old = self.waiting.take();
        if old.is_some() {
            view::queue_microtask(move || drop(old));
        }
    }
    fn detach_load(&self) {
        let old = (self.load_timeout.take(), self.loading.take());
        if old.0.is_some() || old.1.is_some() {
            view::queue_microtask(move || drop(old));
        }
    }

    fn notify(&self, loaded: bool) {
        for subscriber in self.subscribers.take() {
            if loaded {
                (subscriber.on_load)()
            } else {
                (subscriber.on_error)()
            }
        }
    }

    fn abandon(&self) {
        self.clear_retry();
        self.detach_load();
        self.notify(false);
    }

    fn drop_out(self: &Rc<Self>) {
        if self.owns_its_place() {
            CACHE.with(|cache| cache.borrow_mut().remove(&self.src));
        }
        self.abandon();
    }

    fn fail(&self) {
        self.failed_attempts.set(0);
        self.failed_cycles.set(self.failed_cycles.get() + 1);
        self.retry_delay_ms.set(IMAGE_RETRY_INITIAL_DELAY_MS);
        let cooldown = IMAGE_FAILURE_INITIAL_COOLDOWN_MS * 2f64.powi(self.failed_cycles.get() - 1);
        self.failed_until.set(Date::now() + cooldown.min(IMAGE_FAILURE_COOLDOWN_MS));
        self.retry_on_settle.set(false);
        self.abandon();
    }

    fn settle(&self, image: &HtmlImageElement) {
        retain_image(image);
        self.clear_retry();
        self.detach_load();
        self.loaded.set(true);
        self.size.set((image.natural_width(), image.natural_height()));
        self.failed_attempts.set(0);
        self.failed_cycles.set(0);
        self.retry_delay_ms.set(IMAGE_RETRY_INITIAL_DELAY_MS);
        self.failed_until.set(0.0);
        self.retry_on_settle.set(false);
        self.notify(true);
        recovery::resolve(&self.src);
    }

    fn start_load(self: &Rc<Self>) {
        let Ok(image) = HtmlImageElement::new() else { return self.fail() };
        image.set_decoding("async");
        let entry = self.clone();
        let timeout = Timer::after(IMAGE_LOAD_TIMEOUT_MS, with!((entry) move || entry.fail()));
        let load = Listener::new(&image, "load", with!((entry, image) move |_: web::Event| {
            entry.detach_load();
            if is_loaded(&image) {
                entry.settle(&image);
            } else {
                entry.retry_or_fail();
            }
        }));
        let error = Listener::new(&image, "error", move |_: web::Event| {
            entry.detach_load();
            entry.retry_or_fail();
        });
        *self.load_timeout.borrow_mut() = Some(timeout);
        *self.loading.borrow_mut() = Some(Loading { _image: image.clone(), _listeners: [load, error] });
        image.set_src(&self.src);
    }

    fn retry_or_fail(self: &Rc<Self>) {
        if self.subscribers.borrow().is_empty() {
            return self.drop_out();
        }
        let lapsed = attachment_url_expires_at(&self.src).is_some_and(|at| at <= Date::now());
        if self.failed_attempts.get() >= IMAGE_RETRY_ATTEMPT_LIMIT || lapsed {
            return self.fail();
        }
        self.failed_attempts.set(self.failed_attempts.get() + 1);
        if !dom::window().navigator().on_line() {
            let entry = self.clone();
            let _listener = Listener::new(&dom::window(), "online", move |_: web::Event| entry.resume());
            *self.waiting.borrow_mut() = Some(Waiting::Online { _listener });
            return;
        }
        if self.retry_on_settle.replace(false) {
            return self.resume();
        }
        let entry = self.clone();
        let _timer = Timer::after(self.next_delay() as i32, move || entry.resume());
        *self.waiting.borrow_mut() = Some(Waiting::Timer { _timer });
    }

    fn next_delay(&self) -> f64 {
        let delay = self.retry_delay_ms.get();
        let next = (delay + 2.0 * delay * js_sys::Math::random()).min(IMAGE_RETRY_MAX_DELAY_MS);
        self.retry_delay_ms.set(next);
        next
    }

    fn resume(self: &Rc<Self>) {
        self.clear_retry();
        if !self.owns_its_place() {
            self.abandon();
        } else if self.subscribers.borrow().is_empty() {
            self.drop_out();
        } else {
            self.start_load();
        }
    }

    /// Tries again now rather than when the pause is over.
    pub(super) fn expedite(self: &Rc<Self>) {
        let pausing = matches!(&*self.waiting.borrow(), Some(Waiting::Timer { .. }));
        if pausing {
            self.resume();
        } else if self.loading.borrow().is_some() {
            self.retry_on_settle.set(true);
        }
    }
}

thread_local! {
    /// `restoredImageSources` in `BootViewport.ts`: on the screen when the window was closed.
    static RESTORED: RefCell<FxHashSet<String>> = RefCell::default();
}

pub fn remember_restored_images(sources: Vec<String>) {
    RESTORED.with_borrow_mut(|restored| restored.extend(sources));
}
/// Such a picture shows at once, without fading in.
pub fn was_shown_before_restart(src: &str) -> bool {
    RESTORED.with_borrow(|restored| restored.contains(src))
}
pub fn forget_restored_image(src: &str) {
    RESTORED.with_borrow_mut(|restored| restored.remove(src));
}

pub fn has_image(src: &str) -> bool {
    accepts(src) && get(src).is_some_and(|entry| entry.loaded.get())
}

pub fn has_failed_image(src: &str) -> bool {
    accepts(src) && peek(src).is_some_and(|entry| entry.is_cooling_down())
}

/// Width and height of a picture that has loaded.
pub fn image_size(src: &str) -> Option<(u32, u32)> {
    let entry = Some(src).filter(|src| accepts(src)).and_then(get)?;
    let (width, height) = entry.size.get();
    (entry.loaded.get() && width > 0 && height > 0).then_some((width, height))
}

/// An `<img>` of the page has loaded this.
pub fn remember_image(src: &str, image: &HtmlImageElement) {
    if !accepts(src) || !has_source(image, src) || !is_loaded(image) {
        return;
    }
    let entry = get_or_create(src);
    if !entry.loaded.get() {
        entry.settle(image);
    }
}

pub fn forget_image(src: &str) {
    if let Some(entry) = Some(src).filter(|src| accepts(src)).and_then(get) {
        entry.drop_out();
    }
}

/// Loads the picture beside the page. One of the two is called once, perhaps before this answers.
pub fn load_image(src: &str, on_load: impl Fn() + 'static, on_error: impl Fn() + 'static) -> CallOff {
    let nothing = || Box::new(|| ());
    let cached = if accepts(src) { get(src) } else { None };
    if cached.as_ref().is_some_and(|entry| entry.loaded.get()) {
        on_load();
        return nothing();
    }
    let full = |entry: &Rc<Entry>| entry.subscribers.borrow().len() >= MAX_PENDING_IMAGE_CALLBACKS_PER_LOAD;
    if !accepts(src) || cached.as_ref().is_some_and(|entry| entry.is_cooling_down() || full(entry)) {
        on_error();
        return nothing();
    }
    let entry = cached.unwrap_or_else(|| get_or_create(src));
    let subscriber = Rc::new(Subscriber { on_load: Rc::new(on_load), on_error: Rc::new(on_error) });
    entry.subscribers.borrow_mut().push(subscriber.clone());
    if !entry.is_load_in_flight() {
        entry.failed_until.set(0.0);
        entry.start_load();
    }
    Box::new(move || entry.subscribers.borrow_mut().retain(|known| !Rc::ptr_eq(known, &subscriber)))
}

/// An `<img>` of the page could not show this.
pub fn report_image_error(src: &str) {
    if !accepts(src) {
        return;
    }
    let entry = get_or_create(src);
    if entry.is_load_in_flight() || entry.is_cooling_down() {
        return;
    }
    entry.loaded.set(false);
    entry.size.set((0, 0));
    entry.fail();
}

/// Tries a picture that failed again and again, and says when it is there.
pub fn await_image(src: &str, on_load: impl Fn() + 'static) -> CallOff {
    if !accepts(src) {
        return Box::new(|| ());
    }
    if has_image(src) {
        on_load();
        return Box::new(|| ());
    }
    recovery::wait_for(src, Rc::new(on_load))
}

pub fn pin_image(src: &str) -> CallOff {
    load_image(src, || (), || ())
}

pub fn warm_image(src: &str) {
    drop(load_image(src, || (), || ()));
}
