// SPDX-License-Identifier: AGPL-3.0-or-later
// After framer-motion/src/motion

use super::target::{Animate, Initial, MotionStyle, Val, Variants};
use super::transition::Transition;
use std::any::Any;
use std::marker::PhantomData;
use std::rc::Rc;
use view::prelude::*;
use view::{ComponentDef, IntoAttr, IntoHandler, IntoProp};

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
    pub layout: Layout,
    pub style: MotionStyle,
    pub on_animation_start: Option<Callback>,
    pub on_animation_complete: Option<Callback>,
}

#[derive(Clone, PartialEq)]
struct Props {
    tag: &'static str,
    motion: Motion,
    attrs: Attrs,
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
pub struct OrNone<T>(Option<T>);
macro_rules! or_none {
    ($($ty:ty: $($from:ty)*;)*) => {$($(
        impl From<$from> for OrNone<$ty> { fn from(value: $from) -> Self { Self(Some(value.into())) } }
        impl From<Option<$from>> for OrNone<$ty> { fn from(value: Option<$from>) -> Self { Self(value.map(Into::into)) } }
    )*)*};
}
use super::target::Target;
or_none! {
    Initial: Initial Animate Target &Target &'static str bool;
    Animate: Animate Target &Target &'static str;
    Transition: Transition;
    Variants: Variants;
}

macro_rules! html_attrs {
    ($($name:ident $html:literal)*) => {$(
        pub fn $name(mut self, value: impl IntoAttr) -> Self {
            self.attrs = self.attrs.set($html, value);
            self
        }
    )*};
}
macro_rules! html_events {
    ($($name:ident $html:literal)*) => {$(
        pub fn $name<M>(mut self, handler: impl IntoHandler<M>) -> Self {
            self.attrs = self.attrs.on($html, handler);
            self
        }
    )*};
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
    html_attrs! {
        id "id" class_name "class" class "class" role "role" tab_index "tabindex" title "title" href "href"
        src "src" alt "alt" r#type "type" disabled "disabled" draggable "draggable" dir "dir" hidden "hidden"
        target "target" rel "rel" width "width" height "height" loading "loading" decoding "decoding"
        content_editable "contenteditable" inert "inert" cross_origin "crossorigin"
    }
    html_events! {
        on_click "click" on_double_click "dblclick" on_context_menu "contextmenu" on_key_down "keydown" on_key_up "keyup"
        on_mouse_enter "mouseenter" on_mouse_leave "mouseleave" on_mouse_down "mousedown" on_mouse_up "mouseup"
        on_mouse_move "mousemove" on_mouse_over "mouseover" on_mouse_out "mouseout"
        on_pointer_down "pointerdown" on_pointer_up "pointerup" on_pointer_move "pointermove"
        on_pointer_enter "pointerenter" on_pointer_leave "pointerleave" on_pointer_cancel "pointercancel"
        on_focus "focusin" on_blur "focusout" on_wheel "wheel" on_scroll "scroll" on_load "load" on_error "error"
        on_touch_start "touchstart" on_touch_move "touchmove" on_touch_end "touchend"
        on_drag_over "dragover" on_drag_leave "dragleave" on_drop "drop" on_transition_end "transitionend"
    }

    /// Dashed names and `{..attrs}`, in the order they stand.
    pub fn more(mut self, add: impl FnOnce(Attrs) -> Attrs) -> Self {
        self.attrs = add(self.attrs);
        self
    }
    pub fn node(self, key: Option<Str>) -> Node {
        let props = Props { tag: T::TAG, motion: self.motion, attrs: self.attrs, children: self.children };
        Node::component(T::MOVING, key, Rc::new(props), Attrs::new())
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
    a.downcast_ref::<Props>() == b.downcast_ref::<Props>()
}

/// Rough: shows the end of each movement at once.
fn render(props: &dyn Any, rest: &Attrs) -> Node {
    let props = props.downcast_ref::<Props>().expect("props keep their type");
    let Motion { animate, style, variants, .. } = &props.motion;
    let mut shown = style.plain.clone();
    let target = match animate {
        Some(Animate::To(target)) => Some(target.clone()),
        Some(Animate::Variant(name)) => variants.as_ref().and_then(|variants| variants.get(name)).cloned(),
        None => None,
    };
    for (name, value) in target.iter().flat_map(|target| target.values.iter()) {
        if let Val::Num(number) = value {
            if name == "opacity" {
                shown = shown.with("opacity", *number);
            }
        }
    }
    let attrs = props.attrs.clone().set("style", shown).merge(rest.clone());
    Node::element(props.tag, None, attrs, vec![props.children.clone()])
}
