// SPDX-License-Identifier: AGPL-3.0-or-later
// After framer-motion/src/motion

use super::target::{Animate, Initial, MotionStyle, Target, Variants};
use super::presence::PRESENCE;
use super::state::Kind;
use super::transition::Transition;
use super::visual::Moving;
use std::any::Any;
use std::marker::PhantomData;
use std::rc::Rc;
use view::prelude::*;
use view::{ComponentDef, IntoProp, TakesAttrs};

/// `layout`: where the element stands may change by itself; it then glides there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layout {
    #[default]
    No,
    Yes,
    /// Glides, but takes its new size at once.
    Position,
}
impl From<bool> for Layout {
    fn from(yes: bool) -> Self {
        if yes { Layout::Yes } else { Layout::No }
    }
}

/// What a moving element was given.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Motion {
    pub initial: Option<Initial>,
    pub animate: Option<Animate>,
    pub exit: Option<Animate>,
    pub while_hover: Option<Animate>,
    pub while_tap: Option<Animate>,
    pub transition: Option<Transition>,
    pub variants: Option<Variants>,
    /// For variants that depend on it.
    pub custom: Option<f64>,
    pub layout: Layout,
    pub style: MotionStyle,
    pub on_animation_start: Option<Callback>,
    pub on_animation_complete: Option<Callback>,
}

impl Motion {
    pub(crate) fn of(&self, kind: Kind) -> Option<&Animate> {
        match kind {
            Kind::Animate => &self.animate,
            Kind::Hover => &self.while_hover,
            Kind::Tap => &self.while_tap,
            Kind::Exit => &self.exit,
        }
        .as_ref()
    }
    pub(crate) fn resolve(&self, animate: &Animate, custom: Option<f64>) -> Option<Target> {
        match animate {
            Animate::To(target) => Some(target.clone()),
            Animate::Variant(name) => self.variants.as_ref()?.get(name, custom.unwrap_or(0.0)),
        }
    }
}

#[derive(Clone, PartialEq)]
struct Props {
    tag: &'static str,
    motion: Motion,
    children: Node,
}

/// Collects what stands in the tag; `jsx!` calls it.
#[doc(hidden)]
pub struct MotionBuilder<T> {
    motion: Motion,
    attrs: Attrs,
    children: Node,
    tag: PhantomData<T>,
}
impl<T> Default for MotionBuilder<T> {
    fn default() -> Self {
        Self { motion: Motion::default(), attrs: Attrs::new(), children: Node::Empty, tag: PhantomData }
    }
}

macro_rules! motion_props {
    ($($name:ident: $ty:ty;)*) => {$(
        pub fn $name(mut self, value: impl Into<OrNone<$ty>>) -> Self {
            self.motion.$name = value.into().0;
            self
        }
    )*};
}
/// `initial={x}` takes everything that turns into it, and an `Option` of that.
#[doc(hidden)]
pub struct OrNone<T>(pub(super) Option<T>);
macro_rules! or_none {
    ($($ty:ty: $($from:ty)*;)*) => {$($(
        impl From<$from> for OrNone<$ty> { fn from(value: $from) -> Self { Self(Some(value.into())) } }
        impl From<Option<$from>> for OrNone<$ty> { fn from(value: Option<$from>) -> Self { Self(value.map(Into::into)) } }
    )*)*};
}
or_none! {
    Initial: Initial Animate Target &Target &'static str bool;
    Animate: Animate Target &Target &'static str;
    Transition: Transition;
    Variants: Variants &Variants;
    f64: f64 i32;
}

impl<T: MovingTag> MotionBuilder<T> {
    motion_props! {
        initial: Initial;
        animate: Animate;
        exit: Animate;
        while_hover: Animate;
        while_tap: Animate;
        transition: Transition;
        variants: Variants;
        custom: f64;
    }
    pub fn layout(mut self, layout: impl Into<Layout>) -> Self {
        self.motion.layout = layout.into();
        self
    }
    pub fn style(mut self, style: impl Into<MotionStyle>) -> Self {
        self.motion.style = style.into();
        self
    }
    pub fn on_animation_start<M>(mut self, told: impl IntoProp<Option<Callback>, M>) -> Self {
        self.motion.on_animation_start = told.into_prop();
        self
    }
    pub fn on_animation_complete<M>(mut self, told: impl IntoProp<Option<Callback>, M>) -> Self {
        self.motion.on_animation_complete = told.into_prop();
        self
    }
    pub fn children<M>(mut self, children: impl IntoProp<Node, M>) -> Self {
        self.children = children.into_prop();
        self
    }

    #[doc(hidden)]
    pub fn more(mut self, add: impl FnOnce(Attrs) -> Attrs) -> Self {
        self.attrs = add(self.attrs);
        self
    }
    #[doc(hidden)]
    pub fn node(mut self, key: Option<Str>) -> Node {
        // A style that came along in `{..rest}`.
        if let Some(view::Attr::Style(style)) = self.attrs.get("style") {
            if self.motion.style == MotionStyle::default() {
                self.motion.style = style.into();
            }
        }
        let props = Props { tag: T::TAG, motion: self.motion, children: self.children };
        Node::component(T::MOVING, key, Rc::new(props), self.attrs)
    }
}
impl<T: MovingTag> TakesAttrs for MotionBuilder<T> {
    fn attrs_mut(&mut self) -> &mut Attrs {
        &mut self.attrs
    }
}

#[doc(hidden)]
pub trait MovingTag: 'static {
    const TAG: &'static str;
    const MOVING: &'static ComponentDef;
}

macro_rules! tags {
    ($($name:ident $tag:literal)*) => {$(
        #[doc = concat!("`<motion.", $tag, ">`")]
        pub struct $name;
        impl MovingTag for $name {
            const TAG: &'static str = $tag;
            const MOVING: &'static ComponentDef = {
                static DEF: ComponentDef = ComponentDef { name: concat!("motion.", $tag), render, same };
                &DEF
            };
        }
        impl view::Component for $name {
            type Builder = MotionBuilder<$name>;
            const REQUIRED: &'static [&'static str] = &[];
            const DEF: &'static ComponentDef = <$name as MovingTag>::MOVING;
        }
    )*};
}
tags! {
    Div "div" Span "span" Button "button" Img "img" Li "li" Ul "ul" H1 "h1" H2 "h2" H3 "h3" P "p" Section "section"
    Aside "aside" Article "article" A "a" Label "label" Video "video"
}

fn same(a: &dyn Any, b: &dyn Any) -> bool {
    let (a, b) = (a.downcast_ref::<Props>(), b.downcast_ref::<Props>());
    // With `layout` its neighbours may have changed: it has to look where it is.
    a == b && a.is_some_and(|props| props.motion.layout == Layout::No)
}

fn render(props: &dyn Any, rest: &Attrs) -> Node {
    let Some(Props { tag, motion, children }) = props.downcast_ref::<Props>() else { return Node::Empty };
    let presence = use_context(&PRESENCE);
    let moving = use_memo((), || Moving::new(motion, presence.clone()));
    let first_style = use_memo((), || moving.first_style());
    let element = use_ref(|| None::<HtmlElement>);
    moving.before_render(motion);

    use_insertion_effect(Always, {
        let (moving, motion) = (moving.clone(), motion.clone());
        move || moving.update(&motion, presence)
    });
    use_layout_effect((), with!((moving) move || {
        *moving.element.borrow_mut() = element.get();
        move || moving.unmount()
    }));
    use_layout_effect(Always, with!((moving) move || {
        moving.listen();
        moving.leave_or_return();
        moving.after_render();
    }));
    use_effect(Always, with!((moving) move || moving.state.change(&moving, None, None)));

    let mut style = motion.style.as_style();
    for (name, value) in first_style {
        style = style.with(name, value);
    }
    let mut attrs = rest.clone().set("style", style).refer(element);
    if motion.while_tap.is_some() && attrs.get("tabIndex").or(attrs.get("tabindex")).is_none() {
        attrs = attrs.set("tabIndex", 0);
    }
    Node::element(tag, None, attrs, vec![children.clone()])
}
