// SPDX-License-Identifier: AGPL-3.0-or-later

//! React's hooks. The rules are React's: call them in the same order in every
//! render, not inside conditions or loops.

use crate::callback::Callback;
use crate::context::Context;
use crate::handle::{release, Handle};
use crate::instance::{current, Instance};
use crate::schedule::When;
use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

pub(crate) enum Hook {
    /// A value behind a `Copy` handle.
    Kept(u64),
    Effect(Effect),
    Memo(Box<dyn Any>),
    Context(Option<Weak<Instance>>),
}

#[derive(Default)]
pub(crate) struct Effect {
    deps: Option<Box<dyn Any>>,
    pub cleanup: Option<Box<dyn FnOnce()>>,
    pub run: Option<Box<dyn FnOnce() -> Cleanup>>,
}

impl Hook {
    pub fn release(self) {
        if let Hook::Kept(id) = self {
            release(id);
        }
    }
}

/// Finds this call's hook, or makes it in the first render.
#[cfg_attr(debug_assertions, track_caller)]
fn hook<R>(make: impl FnOnce(&Rc<Instance>) -> Hook, read: impl FnOnce(&mut Hook) -> R) -> (Rc<Instance>, usize, R) {
    let instance = current();
    let state = instance.component();
    let place = state.next_hook.replace(state.next_hook.get() + 1);
    if place == state.hooks.borrow().len() {
        // `make` may use anything except hooks.
        let made = make(&instance);
        state.hooks.borrow_mut().push(made);
    }
    #[cfg(debug_assertions)]
    same_order(&instance, place, std::panic::Location::caller());
    let result = read(&mut state.hooks.borrow_mut()[place]);
    (instance, place, result)
}

/// In a debug build: says which component calls other hooks than in its first render, and where.
#[cfg(debug_assertions)]
fn same_order(instance: &Instance, place: usize, now: &'static std::panic::Location<'static>) {
    let state = instance.component();
    let mut called = state.called_at.borrow_mut();
    match called.get(place) {
        None => called.push(now),
        Some(before) if *before == now => return,
        Some(_) => {}
    }
    let what = match state.first_count.get() {
        None => return,
        Some(first) if place >= first => format!("more hooks than in its first render, from {now}"),
        Some(_) => format!("another hook than before: {now} instead of {}", called[place]),
    };
    drop(called);
    say_once(instance, &what);
}

/// In a debug build: a render is over. An early way out must not leave hooks behind it.
#[cfg(debug_assertions)]
pub(crate) fn rendered(instance: &Instance) {
    let state = instance.component();
    let now = state.next_hook.get();
    match state.first_count.get() {
        None => state.first_count.set(Some(now)),
        Some(first) if now < first => {
            let missing = state.called_at.borrow()[now];
            say_once(instance, &format!("fewer hooks than in its first render, without {missing}"));
        }
        Some(_) => {}
    }
}

#[cfg(debug_assertions)]
fn say_once(instance: &Instance, what: &str) {
    if !instance.component().is_told.replace(true) {
        web_sys::console::error_1(&format!("{} calls {what}", instance.name()).into());
    }
}

fn wrong_order() -> ! {
    panic!("{}: hooks were called in another order than before", current().name())
}

// ---- state ----

/// State of a component. `Copy`, so closures use it directly.
/// Reading it while rendering makes that component follow it.
pub struct State<T>(Handle<rx::Obs<T>>);

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for State<T> {}
impl<T> PartialEq for State<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: 'static> State<T> {
    /// State that belongs to no component and is never freed.
    pub fn new(value: T) -> Self {
        Self(Handle::new(rx::Obs::new(value)))
    }
    pub fn get(self) -> T
    where
        T: Clone,
    {
        self.0.value().get()
    }
    /// `f` must not write to this same state.
    pub fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        self.0.value().with(f)
    }
    pub fn set(self, value: T)
    where
        T: PartialEq,
    {
        self.0.value().set(value)
    }
    /// For values that cannot be compared: renders again every time.
    pub fn set_always(self, value: T) {
        self.0.value().set_always(value)
    }
    pub fn update(self, f: impl FnOnce(&mut T)) {
        self.0.value().update(f);
    }
}
impl State<bool> {
    pub fn toggle(self) {
        self.set(!rx::untracked(|| self.get()));
    }
}

/// `useState(init)`.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_state<T: 'static>(init: impl FnOnce() -> T) -> State<T> {
    State(use_handle(|| rx::Obs::new(init())))
}

#[cfg_attr(debug_assertions, track_caller)]
fn use_handle<T: 'static>(init: impl FnOnce() -> T) -> Handle<T> {
    // The typed handle is kept next to its id so that it can be given back.
    let (_, _, handle) = hook(
        |_| Hook::Memo(Box::new(Handle::new(init()))),
        |hook| match hook {
            Hook::Memo(kept) => kept.downcast_ref::<Handle<T>>().copied(),
            _ => None,
        },
    );
    let handle = handle.unwrap_or_else(|| wrong_order());
    hook(|_| Hook::Kept(handle.id()), |_| ());
    handle
}

// ---- refs ----

/// `useRef`: a value that lives as long as the component and renders nothing.
/// `Copy`. For elements: `let field = use_ref(|| None::<HtmlInputElement>)` and `ref={field}`.
pub struct Ref<T>(Handle<RefCell<T>>);

impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Ref<T> {}
impl<T> PartialEq for Ref<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: 'static> Ref<T> {
    pub fn new(value: T) -> Self {
        Self(Handle::new(RefCell::new(value)))
    }
    pub fn get(self) -> T
    where
        T: Clone,
    {
        self.0.value().borrow().clone()
    }
    pub fn set(self, value: T) {
        let old = self.0.value().replace(value);
        drop(old);
    }
    pub fn replace(self, value: T) -> T {
        self.0.value().replace(value)
    }
    pub fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.0.value().borrow())
    }
    pub fn update<R>(self, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.0.value().borrow_mut())
    }
}
impl<T: 'static> Ref<Option<T>> {
    pub fn take(self) -> Option<T> {
        self.replace(None)
    }
}
impl<T> Ref<T> {
    pub(crate) fn id(&self) -> u64 {
        self.0.id()
    }
}

#[cfg_attr(debug_assertions, track_caller)]
pub fn use_ref<T: 'static>(init: impl FnOnce() -> T) -> Ref<T> {
    Ref(use_handle(|| RefCell::new(init())))
}

// ---- memo ----

/// `useMemo(make, deps)`: kept while `deps` stay equal. Values it reads from
/// stores make the component render again as usual, but do not make it run
/// again by themselves; name them in `deps`, or use [`use_computed`].
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_memo<D: PartialEq + 'static, T: Clone + 'static>(deps: D, make: impl FnOnce() -> T) -> T {
    let (instance, place, kept) = hook(
        |_| Hook::Memo(Box::new(None::<(D, T)>)),
        |hook| match hook {
            Hook::Memo(kept) => match kept.downcast_ref::<Option<(D, T)>>() {
                Some(Some((known, value))) if *known == deps => Some(value.clone()),
                Some(_) => None,
                None => wrong_order(),
            },
            _ => wrong_order(),
        },
    );
    kept.unwrap_or_else(|| {
        let value = make();
        instance.component().hooks.borrow_mut()[place] = Hook::Memo(Box::new(Some((deps, value.clone()))));
        value
    })
}

/// `useCallback(f, deps)`: the same function object while `deps` stay equal.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_callback<D: PartialEq + 'static, A: 'static, R: 'static>(
    deps: D,
    f: impl Fn(A) -> R + 'static,
) -> Callback<A, R> {
    use_memo(deps, || Callback::new(f))
}

/// One function object for the life of the component that always runs the
/// closure of the last render.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_latest<A: 'static, R: 'static>(f: impl Fn(A) -> R + 'static) -> Callback<A, R> {
    let last = use_ref(|| None::<Callback<A, R>>);
    last.set(Some(Callback::new(f)));
    use_memo((), move || {
        Callback::new(move |argument| last.get().expect("set in every render").call(argument))
    })
}

/// A value worked out from stores; the component renders again only when the
/// value itself becomes different. `deps` are the plain values it uses.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_computed<D: PartialEq + 'static, T: Clone + PartialEq + 'static>(
    deps: D,
    compute: impl Fn() -> T + 'static,
) -> T {
    use_memo(deps, || Rc::new(rx::Computed::new(compute))).get()
}

// ---- context ----

#[cfg_attr(debug_assertions, track_caller)]
pub fn use_context<T: Clone + PartialEq + 'static>(context: &'static Context<T>) -> T {
    let (_, _, provider) = hook(
        |instance| Hook::Context(instance.provider(context.id()).as_ref().map(Rc::downgrade)),
        |hook| match hook {
            Hook::Context(provider) => provider.as_ref().and_then(Weak::upgrade),
            _ => wrong_order(),
        },
    );
    context.read(provider.map(|provider| provider.provided_value()))
}

// ---- effects ----

/// What an effect leaves behind to undo it.
#[derive(Default)]
pub struct Cleanup(pub(crate) Option<Box<dyn FnOnce()>>);

impl Cleanup {
    pub fn new(undo: impl FnOnce() + 'static) -> Self {
        Self(Some(Box::new(undo)))
    }
    pub const NONE: Cleanup = Cleanup(None);
    /// For who keeps one by hand instead of answering it.
    pub fn run(self) {
        if let Some(undo) = self.0 {
            undo();
        }
    }
}

/// An effect answers nothing, a closure that undoes it, a guard that undoes
/// it when dropped (`Listener`, `Timer`, `rx::Disposer`...), or an `Option` or tuple of guards.
pub trait IntoCleanup {
    fn into_cleanup(self) -> Cleanup;
}
impl IntoCleanup for () {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::NONE
    }
}
impl IntoCleanup for Cleanup {
    fn into_cleanup(self) -> Cleanup {
        self
    }
}
impl<F: FnOnce() + 'static> IntoCleanup for F {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(self)
    }
}
impl<T: IntoCleanup> IntoCleanup for Option<T> {
    fn into_cleanup(self) -> Cleanup {
        self.map_or(Cleanup::NONE, T::into_cleanup)
    }
}
impl<T: IntoCleanup> IntoCleanup for Vec<T> {
    fn into_cleanup(self) -> Cleanup {
        let all: Vec<_> = self.into_iter().filter_map(|part| part.into_cleanup().0).collect();
        Cleanup::new(move || all.into_iter().for_each(|undo| undo()))
    }
}
impl<A: IntoCleanup, B: IntoCleanup> IntoCleanup for (A, B) {
    fn into_cleanup(self) -> Cleanup {
        let (a, b) = (self.0.into_cleanup().0, self.1.into_cleanup().0);
        Cleanup::new(move || [a, b].into_iter().flatten().for_each(|undo| undo()))
    }
}
impl<A: IntoCleanup, B: IntoCleanup, C: IntoCleanup> IntoCleanup for (A, B, C) {
    fn into_cleanup(self) -> Cleanup {
        ((self.0, self.1), self.2).into_cleanup()
    }
}
impl IntoCleanup for rx::Disposer {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(move || self.dispose())
    }
}

/// The dependencies of an effect: it runs again when they change.
/// `()` runs it once; [`Always`] after every render.
pub struct Always;
impl PartialEq for Always {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

#[cfg_attr(debug_assertions, track_caller)]
fn effect<D: PartialEq + 'static, C: IntoCleanup>(deps: D, run: impl FnOnce() -> C + 'static, when: When) {
    let (instance, place, changed) = hook(
        |_| Hook::Effect(Effect::default()),
        |hook| {
            let Hook::Effect(effect) = hook else { wrong_order() };
            let changed = effect.deps.as_ref().and_then(|known| known.downcast_ref::<D>()) != Some(&deps);
            if changed {
                effect.deps = Some(Box::new(deps));
                effect.run = Some(Box::new(move || run().into_cleanup()));
            }
            changed
        },
    );
    if changed {
        instance.component().asked.borrow_mut().push((place, when));
    }
}

/// `useEffect(run, deps)`: after the picture is on the screen.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_effect<D: PartialEq + 'static, C: IntoCleanup>(deps: D, run: impl FnOnce() -> C + 'static) {
    effect(deps, run, When::Passive)
}

/// `useLayoutEffect(run, deps)`: after the page is changed, before it is drawn; the place to measure.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_layout_effect<D: PartialEq + 'static, C: IntoCleanup>(deps: D, run: impl FnOnce() -> C + 'static) {
    effect(deps, run, When::Layout)
}

/// `useInsertionEffect(run, deps)`: before every layout effect; the place to change styles that others measure.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_insertion_effect<D: PartialEq + 'static, C: IntoCleanup>(deps: D, run: impl FnOnce() -> C + 'static) {
    effect(deps, run, When::Insertion)
}

/// Text for `id=` and `aria-labelledby=`, the same for the life of the component.
#[cfg_attr(debug_assertions, track_caller)]
pub fn use_id() -> crate::Str {
    thread_local! {
        static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    use_memo((), || {
        let id = NEXT.with(|next| next.replace(next.get() + 1));
        crate::Str::from(format!("_r_{id}_"))
    })
}
