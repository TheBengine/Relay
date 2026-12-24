// SPDX-License-Identifier: AGPL-3.0-or-later

//! Icons: `<CrownIcon size={16} weight="bold" className={styles.crown} />`.
//!
//! The paths come from Phosphor Icons (MIT, `NOTICE`), as in the present
//! window. Where the source hands an icon on as a value (`icon={CrownIcon}`),
//! the value here is `CrownIcon::ICON`, drawn with `<Icon icon={icon} />`.

mod own;
mod phosphor;

pub use own::*;
pub use phosphor::*;
use std::marker::PhantomData;
use view::{Attrs, Component, ComponentDef, Context, IntoAttr, IntoProp, Node, Str};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Thin,
    Light,
    Regular,
    Bold,
    Fill,
    Duotone,
}

/// `IconContext`: what an icon looks like that says nothing itself. The window
/// provides `Weight::Fill` and no size around everything.
#[derive(Clone, PartialEq)]
pub struct IconStyle {
    pub color: Str,
    pub weight: Weight,
    pub size: Option<Str>,
}
pub static ICON_STYLE: Context<IconStyle> =
    Context::new(|| IconStyle {
        color: Str::Static("currentColor"),
        weight: Weight::Regular,
        size: Some(Str::Static("1em")),
    });

/// An icon as a value; two are equal when they are the same icon.
pub struct IconData {
    pub name: &'static str,
    pub draw: Draw,
}
pub enum Draw {
    /// The path and whether it is the faint one, per weight.
    Paths([&'static [(&'static str, bool)]; 6]),
    /// A shape of our own, such as the channel signs.
    Own(fn(IconProps, Attrs) -> Node),
}
#[derive(Clone, Copy)]
pub struct IconRef(pub &'static IconData);
impl PartialEq for IconRef {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

#[derive(Clone, PartialEq, Default)]
pub struct IconProps {
    pub size: Option<Str>,
    pub color: Option<Str>,
    pub weight: Option<Weight>,
    pub mirrored: bool,
    pub alt: Option<Str>,
    pub class_name: Option<Str>,
    pub children: Node,
}

/// What makes `Name` in `<Name .../>` an icon; written by [`icons!`].
pub trait IsIcon: 'static {
    const ICON: IconRef;
}

/// `icons! { NameIcon [paths of the six weights] }`, or
/// `icons! { NameIcon = draw_function }` for a shape of our own.
#[macro_export]
macro_rules! icons {
    ($($(#[$doc:meta])* $name:ident $([$($weight:tt),* $(,)?])? $(= $draw:path)?)*) => {$(
        $(#[$doc])*
        pub struct $name;
        impl $name {
            pub const ICON: $crate::IconRef = <Self as $crate::IsIcon>::ICON;
        }
        impl $crate::IsIcon for $name {
            const ICON: $crate::IconRef = {
                static DATA: $crate::IconData = $crate::IconData {
                    name: stringify!($name),
                    draw: $($crate::Draw::Paths([$(&$weight),*]))? $($crate::Draw::Own($draw))?,
                };
                $crate::IconRef(&DATA)
            };
        }
        impl $crate::view::Component for $name {
            type Builder = $crate::IconBuilder<$name>;
            const REQUIRED: &'static [&'static str] = &[];
            const DEF: &'static $crate::view::ComponentDef = $crate::ICON_DEF;
        }
    )*};
}
#[doc(hidden)]
pub use view;

#[derive(Clone, PartialEq)]
struct Shown {
    icon: IconRef,
    props: IconProps,
}
#[doc(hidden)]
pub const ICON_DEF: &ComponentDef = {
    static DEF: ComponentDef = ComponentDef {
        name: "Icon",
        render: |props, rest| {
            let Shown { icon, props } = props.downcast_ref::<Shown>().expect("props keep their type").clone();
            draw(icon, props, rest.clone())
        },
        same: |a, b| a.downcast_ref::<Shown>() == b.downcast_ref::<Shown>(),
    };
    &DEF
};

/// Shapes of our own may call hooks, so another shape in the same place is another component.
const OWN_DEF: &ComponentDef = {
    static DEF: ComponentDef = ComponentDef {
        name: "OwnIcon",
        render: |props, rest| {
            let Shown { icon, props } = props.downcast_ref::<Shown>().expect("props keep their type").clone();
            match &icon.0.draw {
                Draw::Own(draw) => draw(props, rest.clone()),
                Draw::Paths(_) => Node::Empty,
            }
        },
        same: |a, b| a.downcast_ref::<Shown>() == b.downcast_ref::<Shown>(),
    };
    &DEF
};

macro_rules! setters {
    ($($name:ident: $ty:ty),* $(,)?) => {$(
        pub fn $name<M>(mut self, value: impl IntoProp<$ty, M>) -> Self {
            self.props.$name = value.into_prop();
            self
        }
    )*};
}

/// Set by `jsx!`.
#[doc(hidden)]
pub struct IconBuilder<I> {
    props: IconProps,
    icon: Option<IconRef>,
    attrs: Attrs,
    of: PhantomData<I>,
}
impl<I> Default for IconBuilder<I> {
    fn default() -> Self {
        Self { props: IconProps::default(), icon: None, attrs: Attrs::new(), of: PhantomData }
    }
}
/// Everything else goes to the `<svg>`.
impl<I> view::TakesAttrs for IconBuilder<I> {
    fn attrs_mut(&mut self) -> &mut Attrs {
        &mut self.attrs
    }
}
impl<I> IconBuilder<I> {
    setters! { color: Option<Str>, mirrored: bool, alt: Option<Str>, class_name: Option<Str>, children: Node }

    /// A number or a length such as `"1em"`.
    pub fn size(mut self, size: impl IntoAttr) -> Self {
        self.props.size = Attrs::new().set("size", size).text("size");
        self
    }
    pub fn weight(mut self, weight: impl IntoWeight) -> Self {
        self.props.weight = weight.into_weight();
        self
    }
    pub fn more(mut self, add: impl FnOnce(Attrs) -> Attrs) -> Self {
        self.attrs = add(self.attrs);
        self
    }
    fn show(self, icon: IconRef, key: Option<Str>) -> Node {
        Node::component(ICON_DEF, key, std::rc::Rc::new(Shown { icon, props: self.props }), self.attrs)
    }
}
impl<I: IsIcon> IconBuilder<I> {
    pub fn node(self, key: Option<Str>) -> Node {
        self.show(I::ICON, key)
    }
}

/// `<Icon icon={icon} size={16} />` for an icon that is only known when it is drawn.
pub struct Icon;
#[doc(hidden)]
pub struct Chosen;
impl Component for Icon {
    type Builder = IconBuilder<Chosen>;
    const REQUIRED: &'static [&'static str] = &["icon"];
    const DEF: &'static ComponentDef = ICON_DEF;
}
impl IconBuilder<Chosen> {
    pub fn icon(mut self, icon: IconRef) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn node(mut self, key: Option<Str>) -> Node {
        match self.icon.take() {
            Some(icon) => self.show(icon, key),
            None => Node::Empty,
        }
    }
}

pub trait IntoWeight {
    fn into_weight(self) -> Option<Weight>;
}
impl IntoWeight for Weight {
    fn into_weight(self) -> Option<Weight> {
        Some(self)
    }
}
impl IntoWeight for Option<Weight> {
    fn into_weight(self) -> Option<Weight> {
        self
    }
}
impl IntoWeight for &str {
    fn into_weight(self) -> Option<Weight> {
        Some(match self {
            "thin" => Weight::Thin,
            "light" => Weight::Light,
            "regular" => Weight::Regular,
            "bold" => Weight::Bold,
            "fill" => Weight::Fill,
            "duotone" => Weight::Duotone,
            _ => return None,
        })
    }
}

fn draw(icon: IconRef, props: IconProps, rest: Attrs) -> Node {
    let around = view::use_context(&ICON_STYLE);
    let paths = match &icon.0.draw {
        Draw::Own(_) => {
            let key = Some(icon.0.name.into());
            return Node::component(OWN_DEF, key, std::rc::Rc::new(Shown { icon, props }), rest);
        }
        Draw::Paths(weights) => weights[props.weight.unwrap_or(around.weight) as usize],
    };
    let size = props.size.or(around.size);
    let mut attrs = Attrs::new()
        .set("xmlns", "http://www.w3.org/2000/svg")
        .set("width", size.clone())
        .set("height", size)
        .set("fill", props.color.unwrap_or(around.color))
        .set("viewBox", "0 0 256 256");
    if props.mirrored {
        attrs = attrs.set("transform", "scale(-1, 1)");
    }
    if let Some(class) = props.class_name {
        attrs = attrs.set("class", class);
    }
    let title = props.alt.filter(|alt| !alt.is_empty());
    let title = title.map(|alt| Node::element("title", None, Attrs::new(), vec![Node::Text(alt)]));
    let paths = paths.iter().map(|(d, faint)| {
        let path = Attrs::new().set("d", *d).set("opacity", faint.then_some("0.2"));
        Node::element("path", None, path, Vec::new())
    });
    let children = vec![title.unwrap_or_default(), props.children, Node::fragment(paths.collect())];
    Node::element("svg", None, attrs.merge(rest), children)
}
