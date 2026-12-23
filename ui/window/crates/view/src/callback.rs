// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::text::Str;
use std::rc::Rc;

/// A function given to a component: `on_close: Callback`,
/// `on_pick: Callback<Emoji>`, `render: Callback<Item, Node>`. Two are equal
/// when they are the same function object, as in JavaScript.
pub struct Callback<A = (), R = ()>(Rc<dyn Fn(A) -> R>);

impl<A, R> Callback<A, R> {
    pub fn new(f: impl Fn(A) -> R + 'static) -> Self {
        Self(Rc::new(f))
    }

    pub fn call(&self, argument: A) -> R {
        (self.0)(argument)
    }

    pub(crate) fn address(&self) -> usize {
        Rc::as_ptr(&self.0) as *const () as usize
    }
}
impl<R> Callback<(), R> {
    pub fn run(&self) -> R {
        self.call(())
    }
}
impl<A, R> Clone for Callback<A, R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<A, R> PartialEq for Callback<A, R> {
    fn eq(&self, other: &Self) -> bool {
        self.address() == other.address()
    }
}

/// How `jsx!` hands a value to a prop: the value itself, `Some` of it for an
/// optional prop, text for a `Str`, a closure for a [`Callback`].
pub trait IntoProp<T, Marker = ()> {
    fn into_prop(self) -> T;
}
impl<T> IntoProp<T> for T {
    fn into_prop(self) -> T {
        self
    }
}
impl<T> IntoProp<Option<T>> for T {
    fn into_prop(self) -> Option<T> {
        Some(self)
    }
}
impl<T: Clone> IntoProp<T> for &T {
    fn into_prop(self) -> T {
        self.clone()
    }
}
#[doc(hidden)]
pub struct AsText;
macro_rules! texts {
    ($($ty:ty)*) => {$(
        impl IntoProp<Str, AsText> for $ty { fn into_prop(self) -> Str { self.into() } }
        impl IntoProp<Option<Str>, AsText> for $ty { fn into_prop(self) -> Option<Str> { Some(self.into()) } }
    )*};
}
texts!(&'static str String &String);
impl IntoProp<Option<Str>, AsText> for &Str {
    fn into_prop(self) -> Option<Str> {
        Some(self.clone())
    }
}
#[doc(hidden)]
pub struct AsFn;
impl<A, R, F: Fn(A) -> R + 'static> IntoProp<Callback<A, R>, AsFn> for F {
    fn into_prop(self) -> Callback<A, R> {
        Callback::new(self)
    }
}
impl<A, R, F: Fn(A) -> R + 'static> IntoProp<Option<Callback<A, R>>, AsFn> for F {
    fn into_prop(self) -> Option<Callback<A, R>> {
        Some(Callback::new(self))
    }
}
#[doc(hidden)]
pub struct AsPlainFn;
impl<R, F: Fn() -> R + 'static> IntoProp<Callback<(), R>, AsPlainFn> for F {
    fn into_prop(self) -> Callback<(), R> {
        Callback::new(move |()| self())
    }
}
impl<R, F: Fn() -> R + 'static> IntoProp<Option<Callback<(), R>>, AsPlainFn> for F {
    fn into_prop(self) -> Option<Callback<(), R>> {
        Some(Callback::new(move |()| self()))
    }
}
#[doc(hidden)]
pub struct AsNode;
macro_rules! nodes {
    ($($ty:ty)*) => {$(
        impl IntoProp<crate::Node, AsNode> for $ty { fn into_prop(self) -> crate::Node { crate::IntoNode::into_node(self) } }
    )*};
}
nodes!(&'static str String Str &Str Option<crate::Node> Vec<crate::Node> i32 u32 usize);

/// A prop that is text, or a function whose answer is only made when it is shown:
/// `text="Mute"` or `text={move || jsx!(<b>{name}</b>)}`.
#[derive(Clone, PartialEq)]
pub enum LazyText {
    Text(Str),
    Make(Callback<(), crate::Node>),
}
impl LazyText {
    pub fn make(&self) -> crate::Node {
        match self {
            LazyText::Text(text) => crate::IntoNode::into_node(text),
            LazyText::Make(make) => make.run(),
        }
    }
}
macro_rules! lazy_texts {
    ($($ty:ty)*) => {$(
        impl IntoProp<LazyText, AsText> for $ty { fn into_prop(self) -> LazyText { LazyText::Text(self.into()) } }
        impl IntoProp<Option<LazyText>, AsText> for $ty { fn into_prop(self) -> Option<LazyText> { Some(LazyText::Text(self.into())) } }
    )*};
}
lazy_texts!(&'static str String &String Str &Str);
impl<F: Fn() -> crate::Node + 'static> IntoProp<LazyText, AsPlainFn> for F {
    fn into_prop(self) -> LazyText {
        LazyText::Make(Callback::new(move |()| self()))
    }
}
impl<F: Fn() -> crate::Node + 'static> IntoProp<Option<LazyText>, AsPlainFn> for F {
    fn into_prop(self) -> Option<LazyText> {
        Some(self.into_prop())
    }
}
impl IntoProp<LazyText, AsFn> for Callback<(), crate::Node> {
    fn into_prop(self) -> LazyText {
        LazyText::Make(self)
    }
}

/// Clones names before a closure takes them:
/// `with!((user, on_close) move |e: MouseEvent| { ... })`.
#[macro_export]
macro_rules! with {
    (($($name:ident),* $(,)?) $closure:expr) => {{
        $(#[allow(unused_mut)] let mut $name = ::std::clone::Clone::clone(&$name);)*
        $closure
    }};
}
