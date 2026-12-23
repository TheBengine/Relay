// SPDX-License-Identifier: AGPL-3.0-or-later

//! Attributes, style, class names, refs and handlers of an element.

use crate::callback::{Callback, IntoProp};
use crate::events::{EventArg, Fired};
use crate::hooks::Ref;
use crate::text::Str;
use std::rc::Rc;
use wasm_bindgen::JsCast;

/// A list of attributes in the order they were given; a later one wins.
/// Cheap to clone. Written by `jsx!`, or by hand:
/// `Attrs::new().set("data-flx", "a.b").on("click", |e: MouseEvent| ...)`.
#[derive(Clone, Default)]
pub struct Attrs(Option<Rc<Vec<(Str, Attr)>>>);

/// Before the name of a handler added by [`Attrs::also_on`].
pub(crate) const ALSO: &str = "also:";

#[derive(Clone)]
pub enum Attr {
    /// Not there; also takes away one that was given before.
    None,
    Text(Str),
    Bool(bool),
    Style(Style),
    /// `dangerouslySetInnerHTML`.
    Html(Str),
    On(Handler),
    Refs(Vec<RefTarget>),
}

#[derive(Clone)]
pub struct Handler(pub(crate) Rc<dyn Fn(&Fired)>, Option<Rc<Vec<Handler>>>);

impl Handler {
    /// Runs the handler with an event that another handler got.
    pub fn call(&self, fired: &Fired) {
        (self.0)(fired)
    }

    /// `(e) => { self(e); then(e); }`; either may be missing.
    pub fn both(first: Option<Handler>, then: Option<Handler>) -> Option<Handler> {
        match (first, then) {
            (Some(first), Some(then)) => Some(Handler(Rc::new(move |fired| {
                first.call(fired);
                then.call(fired);
            }), None)),
            (first, then) => first.or(then),
        }
    }

    /// What several wrappers added. One that comes back with the attributes it was put on runs once all the same.
    fn besides(&self, more: &Handler) -> Handler {
        let parts = |handler: &Handler| handler.1.clone().unwrap_or_else(|| Rc::new(vec![handler.clone()]));
        let mut all = parts(self).to_vec();
        for part in parts(more).iter() {
            if !all.iter().any(|known| Rc::ptr_eq(&known.0, &part.0)) {
                all.push(part.clone());
            }
        }
        if all.len() == 1 {
            return all.remove(0);
        }
        let all = Rc::new(all);
        let run = Rc::new(run_all(all.clone()));
        Handler(run, Some(all))
    }
}
fn run_all(all: Rc<Vec<Handler>>) -> impl Fn(&Fired) {
    move |fired| all.iter().for_each(|part| part.call(fired))
}

/// Who is told which DOM element this became, and that it is gone (`None`).
#[derive(Clone)]
pub struct RefTarget {
    pub(crate) id: (usize, u64),
    pub(crate) tell: Rc<dyn Fn(Option<&web_sys::Element>)>,
}

impl Attrs {
    pub fn new() -> Self {
        Self(None)
    }

    pub(crate) fn list(&self) -> &[(Str, Attr)] {
        self.0.as_ref().map_or(&[], |list| list.as_slice())
    }

    pub fn is_empty(&self) -> bool {
        self.list().is_empty()
    }

    #[doc(hidden)]
    pub fn put(mut self, name: impl Into<Str>, value: Attr) -> Self {
        self.put_one(name.into(), value);
        self
    }

    fn put_one(&mut self, name: Str, value: Attr) {
        let list = Rc::make_mut(self.0.get_or_insert_with(|| Rc::new(Vec::with_capacity(6))));
        match list.iter_mut().find(|(known, _)| *known == name) {
            Some((name, old)) => {
                if let (Attr::On(first), Attr::On(second), true) = (&*old, &value, name.starts_with(ALSO)) {
                    *old = Attr::On(first.besides(second));
                } else if let (Attr::Refs(old), Attr::Refs(new)) = (&mut *old, &value) {
                    // Every ref given along the way is told.
                    for target in new {
                        if !old.iter().any(|known| known.id == target.id) {
                            old.push(target.clone());
                        }
                    }
                } else {
                    *old = value;
                }
            }
            None => list.push((name, value)),
        }
    }

    pub fn set(self, name: impl Into<Str>, value: impl IntoAttr) -> Self {
        self.put(name, value.into_attr())
    }

    /// `name` as the browser has it: `"click"`, `"contextmenu"`, `"mouseenter"`, `"focusin"`.
    pub fn on<M>(self, name: &str, handler: impl IntoHandler<M>) -> Self {
        let name = format!("on:{name}");
        match handler.into_handler() {
            Some(handler) => self.put(name, Attr::On(handler)),
            None => self,
        }
    }

    /// A handler besides the element's own one: it runs first, whoever else sets `on`.
    /// For wrappers (tooltips, popouts) that put handlers on a child given to them:
    /// `child.with_attrs(Attrs::new().also_on("click", ...))` also works when the child
    /// is a component with an `on_click` of its own that spreads `{..rest}`.
    pub fn also_on<M>(self, name: &str, handler: impl IntoHandler<M>) -> Self {
        self.also(format!("{ALSO}on:{name}"), handler)
    }
    pub fn also_on_capture<M>(self, name: &str, handler: impl IntoHandler<M>) -> Self {
        self.also(format!("{ALSO}capture:{name}"), handler)
    }
    fn also<M>(self, name: String, handler: impl IntoHandler<M>) -> Self {
        match handler.into_handler() {
            Some(handler) => self.put(name, Attr::On(handler)),
            None => self,
        }
    }

    pub fn on_capture<M>(self, name: &str, handler: impl IntoHandler<M>) -> Self {
        let name = format!("capture:{name}");
        match handler.into_handler() {
            Some(handler) => self.put(name, Attr::On(handler)),
            None => self,
        }
    }

    pub fn refer<M>(self, target: impl IntoRef<M>) -> Self {
        match target.into_ref() {
            Some(target) => self.put("ref", Attr::Refs(vec![target])),
            None => self,
        }
    }

    /// `{...self, ...more}`; refs of both stay.
    pub fn merge(mut self, more: Attrs) -> Self {
        if self.0.is_none() {
            return more;
        }
        for (name, value) in more.list() {
            self.put_one(name.clone(), value.clone());
        }
        self
    }

    /// `merge`, but what both sides have is kept: class names are joined, styles
    /// merged and the handlers of both run, those of `more` first.
    pub fn join(mut self, more: Attrs) -> Self {
        for (name, value) in more.list() {
            let value = match (self.get(name), value) {
                (Some(Attr::Text(old)), Attr::Text(new)) if name == "class" => Attr::Text(crate::cx![old, new]),
                (Some(Attr::Style(old)), Attr::Style(new)) => Attr::Style(old.clone().merge(new.clone())),
                (Some(Attr::On(old)), Attr::On(new)) if !name.starts_with(ALSO) => {
                    Handler::both(Some(new.clone()), Some(old.clone())).map_or(Attr::None, Attr::On)
                }
                _ => value.clone(),
            };
            self.put_one(name.clone(), value);
        }
        self
    }

    /// As [`Attrs::merge`], but where both have a handler both run, this one's first.
    pub fn chain(self, more: Attrs) -> Self {
        let mut all = self;
        for (name, value) in more.list() {
            let value = match (all.get(name), value) {
                (Some(Attr::On(first)), Attr::On(second)) if !name.starts_with(ALSO) => Handler::both(Some(first.clone()), Some(second.clone())).map_or(Attr::None, Attr::On),
                _ => value.clone(),
            };
            all.put_one(name.clone(), value);
        }
        all
    }

    /// As [`Attrs::merge`], but where both have a handler both run, first that of `more`, and styles are put together.
    pub fn merge_both(self, more: Attrs) -> Self {
        let both = more.list().iter().map(|(name, value)| {
            let value = match (self.get(name), value) {
                (Some(Attr::On(own)), Attr::On(handler)) if !name.starts_with(ALSO) => {
                    Handler::both(Some(handler.clone()), Some(own.clone())).map_or(Attr::None, Attr::On)
                }
                (Some(Attr::Style(own)), Attr::Style(style)) => Attr::Style(own.clone().merge(style.clone())),
                _ => value.clone(),
            };
            (name.clone(), value)
        });
        let both = Attrs(Some(Rc::new(both.collect())));
        self.merge(both)
    }

    pub fn without(self, names: &[&str]) -> Self {
        if !self.list().iter().any(|(name, _)| names.contains(&name.as_str())) {
            return self;
        }
        let kept = self.list().iter().filter(|(name, _)| !names.contains(&name.as_str()));
        Self(Some(Rc::new(kept.cloned().collect())))
    }

    pub fn get(&self, name: &str) -> Option<&Attr> {
        self.list().iter().find(|(known, _)| known == name).map(|(_, value)| value)
    }

    pub fn text(&self, name: &str) -> Option<Str> {
        match self.get(name)? {
            Attr::Text(text) => Some(text.clone()),
            Attr::Bool(value) => Some(if *value { "true" } else { "false" }.into()),
            _ => None,
        }
    }

    /// The handler for an event such as `"click"`, to call it from another one.
    pub fn handler(&self, name: &str) -> Option<Handler> {
        self.list().iter().find_map(|(known, value)| match value {
            Attr::On(handler) if known.strip_prefix("on:") == Some(name) => Some(handler.clone()),
            _ => None,
        })
    }

    /// As `handler`, with what was put beside it by `also_on`.
    pub fn every_handler(&self, name: &str) -> Option<Handler> {
        self.handler_named(&format!("on:{name}"))
    }

    /// Takes the handler for an event such as `"click"` out, for a component that puts its own in its place.
    pub fn take_handler(&mut self, name: &str) -> Option<Handler> {
        let handler = self.handler(name)?;
        *self = std::mem::take(self).without(&[&format!("on:{name}")]);
        Some(handler)
    }

    pub(crate) fn handler_named(&self, name: &str) -> Option<Handler> {
        let own = match self.get(name) {
            Some(Attr::On(handler)) => Some(handler.clone()),
            _ => None,
        };
        let is_added = |known: &str| known.strip_prefix(ALSO) == Some(name);
        match self.list().iter().find(|(known, _)| is_added(known)) {
            Some((_, Attr::On(added))) => Handler::both(Some(added.clone()), own),
            _ => own,
        }
    }

    pub(crate) fn refs(&self) -> &[RefTarget] {
        match self.get("ref") {
            Some(Attr::Refs(targets)) => targets,
            _ => &[],
        }
    }
}

/// Handlers are new closures in every render, so attributes that hold any
/// count as different, as in React.
impl PartialEq for Attrs {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                Rc::ptr_eq(a, b)
                    || (a.len() == b.len()
                        && a.iter().zip(b.iter()).all(|(a, b)| a.0 == b.0 && a.1.is_same(&b.1)))
            }
            _ => self.is_empty() && other.is_empty(),
        }
    }
}

impl Attr {
    pub(crate) fn is_same(&self, other: &Attr) -> bool {
        match (self, other) {
            (Attr::None, Attr::None) => true,
            (Attr::Text(a), Attr::Text(b)) | (Attr::Html(a), Attr::Html(b)) => a == b,
            (Attr::Bool(a), Attr::Bool(b)) => a == b,
            (Attr::Style(a), Attr::Style(b)) => a == b,
            (Attr::On(a), Attr::On(b)) => Rc::ptr_eq(&a.0, &b.0),
            (Attr::Refs(a), Attr::Refs(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.id == b.id)
            }
            _ => false,
        }
    }
}

pub trait IntoAttr {
    fn into_attr(self) -> Attr;
}
impl IntoAttr for Attr {
    fn into_attr(self) -> Attr {
        self
    }
}
impl IntoAttr for bool {
    fn into_attr(self) -> Attr {
        Attr::Bool(self)
    }
}
impl IntoAttr for Style {
    fn into_attr(self) -> Attr {
        Attr::Style(self)
    }
}
impl IntoAttr for &Style {
    fn into_attr(self) -> Attr {
        Attr::Style(self.clone())
    }
}
impl<T: IntoAttr> IntoAttr for Option<T> {
    fn into_attr(self) -> Attr {
        self.map_or(Attr::None, T::into_attr)
    }
}
macro_rules! text_attrs {
    ($($ty:ty)*) => {$(
        impl IntoAttr for $ty { fn into_attr(self) -> Attr { Attr::Text(self.into()) } }
    )*};
}
text_attrs!(&'static str String &String Str &Str);
macro_rules! number_attrs {
    ($($ty:ty)*) => {$(
        impl IntoAttr for $ty { fn into_attr(self) -> Attr { Attr::Text(self.to_string().into()) } }
    )*};
}
number_attrs!(i32 i64 u32 u64 usize isize f64 f32 u8 u16);

/// Inline style. Names as in CSS: `style! { "width" => px(40), "--glow" => color }`.
/// A value of `None` leaves the property out.
#[derive(Clone, Default, PartialEq)]
pub struct Style(pub(crate) Rc<Vec<(Str, Str)>>);

impl Style {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, name: impl Into<Str>, value: impl IntoAttr) -> Self {
        let name = name.into();
        let list = Rc::make_mut(&mut self.0);
        // What is said again keeps its place, as in a JavaScript object.
        let at = list.iter().position(|(known, _)| *known == name);
        match (value.into_attr(), at) {
            (Attr::Text(value), Some(at)) if !value.is_empty() => list[at].1 = value,
            (Attr::Text(value), None) if !value.is_empty() => list.push((name, value)),
            (_, Some(at)) => {
                list.remove(at);
            }
            _ => {}
        }
        self
    }

    pub fn merge(mut self, more: Style) -> Self {
        for (name, value) in more.0.iter() {
            self = self.with(name, value);
        }
        self
    }

    pub fn iter(&self) -> impl Iterator<Item = &(Str, Str)> + Clone {
        self.0.iter()
    }

    pub fn get(&self, name: &str) -> Option<&Str> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, value)| value)
    }
}

/// A length as React writes a bare number: `40` becomes `40px`, `0` becomes `0px`.
pub fn px(value: impl Into<f64>) -> Str {
    format!("{}px", value.into()).into()
}

#[macro_export]
macro_rules! style {
    ($($name:expr => $value:expr),* $(,)?) => {
        $crate::Style::new()$(.with($name, $value))*
    };
}

/// `clsx(...)`: `cx![styles::row, (selected, styles::selected), class_name]`.
#[macro_export]
macro_rules! cx {
    ($($part:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut class = ::std::string::String::new();
        $($crate::IntoClass::add_to($part, &mut class);)*
        $crate::Str::from(class)
    }};
}

pub trait IntoClass {
    fn add_to(self, class: &mut String);
}
fn add(class: &mut String, part: &str) {
    if !part.is_empty() {
        if !class.is_empty() {
            class.push(' ');
        }
        class.push_str(part);
    }
}
impl IntoClass for &str {
    fn add_to(self, class: &mut String) {
        add(class, self)
    }
}
impl IntoClass for String {
    fn add_to(self, class: &mut String) {
        add(class, &self)
    }
}
impl IntoClass for Str {
    fn add_to(self, class: &mut String) {
        add(class, &self)
    }
}
impl IntoClass for &Str {
    fn add_to(self, class: &mut String) {
        add(class, self)
    }
}
impl<T: IntoClass> IntoClass for Option<T> {
    fn add_to(self, class: &mut String) {
        if let Some(part) = self {
            part.add_to(class)
        }
    }
}
impl<T: IntoClass> IntoClass for (bool, T) {
    fn add_to(self, class: &mut String) {
        if self.0 {
            self.1.add_to(class)
        }
    }
}

/// What an `on...={}` attribute takes: `|e: MouseEvent| ...`, `|| ...`, a
/// [`Callback`], a [`Handler`], or an `Option` of one.
pub trait IntoHandler<Marker> {
    fn into_handler(self) -> Option<Handler>;
}
impl<E: EventArg, F: Fn(E) + 'static> IntoHandler<(E,)> for F {
    fn into_handler(self) -> Option<Handler> {
        Some(Handler(Rc::new(move |fired| self(E::from_fired(fired))), None))
    }
}
impl<F: Fn() + 'static> IntoHandler<()> for F {
    fn into_handler(self) -> Option<Handler> {
        Some(Handler(Rc::new(move |_| self()), None))
    }
}
#[doc(hidden)]
pub struct WithCallback<E>(E);
impl<E: EventArg> IntoHandler<WithCallback<E>> for Callback<E> {
    fn into_handler(self) -> Option<Handler> {
        Some(Handler(Rc::new(move |fired| self.call(E::from_fired(fired))), None))
    }
}
#[doc(hidden)]
pub struct WithPlainCallback;
impl IntoHandler<WithPlainCallback> for Callback {
    fn into_handler(self) -> Option<Handler> {
        Some(Handler(Rc::new(move |_| self.call(())), None))
    }
}
#[doc(hidden)]
pub struct WithHandler;
impl IntoHandler<WithHandler> for Handler {
    fn into_handler(self) -> Option<Handler> {
        Some(self)
    }
}
#[doc(hidden)]
pub struct Maybe<M>(M);
impl<M, H: IntoHandler<M>> IntoHandler<Maybe<M>> for Option<H> {
    fn into_handler(self) -> Option<Handler> {
        self?.into_handler()
    }
}

/// What `ref={}` takes: a `Ref<Option<HtmlElement>>` (any element type), a
/// `Callback<Option<web::Element>>`, a [`RefTarget`], or an `Option` of one.
pub trait IntoRef<Marker> {
    fn into_ref(self) -> Option<RefTarget>;
}
impl<T: JsCast + Clone + 'static> IntoRef<()> for Ref<Option<T>> {
    fn into_ref(self) -> Option<RefTarget> {
        let tell = move |element: Option<&web_sys::Element>| {
            self.set(element.map(|element| element.clone().unchecked_into()));
        };
        Some(RefTarget { id: (0, self.id()), tell: Rc::new(tell) })
    }
}
impl IntoRef<()> for Callback<Option<web_sys::Element>> {
    fn into_ref(self) -> Option<RefTarget> {
        let id = (self.address(), 0);
        Some(RefTarget { id, tell: Rc::new(move |element| self.call(element.cloned())) })
    }
}
impl IntoRef<()> for &Callback<Option<web_sys::Element>> {
    fn into_ref(self) -> Option<RefTarget> {
        self.clone().into_ref()
    }
}
impl IntoRef<()> for RefTarget {
    fn into_ref(self) -> Option<RefTarget> {
        Some(self)
    }
}
impl<R: IntoRef<()>> IntoRef<Maybe<()>> for Option<R> {
    fn into_ref(self) -> Option<RefTarget> {
        self?.into_ref()
    }
}

/// A prop that names an element: takes a `Ref<Option<HtmlButtonElement>>` (any element type) or an `Option` of one.
#[derive(Clone)]
pub struct ElementRef {
    id: u64,
    read: Rc<dyn Fn() -> Option<web_sys::Element>>,
}
impl ElementRef {
    /// One that is looked up when asked for; `of` is the element it belongs to.
    pub fn found<T: 'static>(of: Ref<Option<T>>, read: impl Fn() -> Option<web_sys::Element> + 'static) -> Self {
        Self { id: of.id(), read: Rc::new(read) }
    }

    pub fn get(&self) -> Option<web_sys::Element> {
        (self.read)()
    }
}
impl PartialEq for ElementRef {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<T: JsCast + Clone + 'static> From<Ref<Option<T>>> for ElementRef {
    fn from(element: Ref<Option<T>>) -> Self {
        Self { id: element.id(), read: Rc::new(move || element.get().map(JsCast::unchecked_into)) }
    }
}
/// One that is looked for each time.
impl From<Callback<(), Option<web_sys::HtmlElement>>> for ElementRef {
    fn from(find: Callback<(), Option<web_sys::HtmlElement>>) -> Self {
        Self { id: find.address() as u64, read: Rc::new(move || find.run().map(Into::into)) }
    }
}
#[doc(hidden)]
pub struct AsElementRef;
impl<T: JsCast + Clone + 'static> IntoProp<ElementRef, AsElementRef> for Ref<Option<T>> {
    fn into_prop(self) -> ElementRef {
        self.into()
    }
}
impl<T: JsCast + Clone + 'static> IntoProp<Option<ElementRef>, AsElementRef> for Ref<Option<T>> {
    fn into_prop(self) -> Option<ElementRef> {
        Some(self.into())
    }
}
impl<T: JsCast + Clone + 'static> IntoProp<Option<ElementRef>, AsElementRef> for Option<Ref<Option<T>>> {
    fn into_prop(self) -> Option<ElementRef> {
        self.map(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many wrappers' handlers a press runs.
    fn added(attrs: &Attrs) -> usize {
        match attrs.get("also:on:click") {
            Some(Attr::On(handler)) => handler.1.as_ref().map_or(1, |parts| parts.len()),
            _ => 0,
        }
    }

    #[test]
    fn added_handlers_run_once() {
        let own = Attrs::new().also_on("click", || ());
        let other = Attrs::new().also_on("click", || ());
        assert_eq!(added(&own.clone().merge(own.clone())), 1);
        let both = own.clone().merge(other.clone());
        assert_eq!(added(&both), 2);
        for again in [own.clone().merge(both.clone()), own.clone().join(both.clone()), own.clone().merge_both(both.clone()), both.clone().chain(own)] {
            assert_eq!(added(&again), 2);
        }
    }
}
