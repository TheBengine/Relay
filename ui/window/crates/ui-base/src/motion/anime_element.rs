// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/motion/AnimeElement.tsx

use super::anime::{anime, Anime, TRANSFORMS};
use super::anime_presence::{Leaving, PRESENCE};
use super::element::OrNone;
use super::{css, Target, Transition, Val};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;
use view::prelude::*;
use view::{IntoProp, TakesAttrs};

/// `from={false}`: it is there at once. `leave={false}`: it goes at once.
#[doc(hidden)]
#[derive(Clone, Default, PartialEq)]
pub enum Given {
    #[default]
    Nothing,
    No,
    To(Target),
}
impl Given {
    fn target(&self) -> Option<&Target> {
        match self {
            Given::To(target) => Some(target),
            _ => None,
        }
    }
}
impl From<bool> for Given {
    fn from(_: bool) -> Self {
        Given::No
    }
}
impl From<Target> for Given {
    fn from(target: Target) -> Self {
        Given::To(target)
    }
}
impl From<&Target> for Given {
    fn from(target: &Target) -> Self {
        Given::To(target.clone())
    }
}
impl<T: Into<Given>> From<Option<T>> for Given {
    /// `None` is `false`, as `reduced ? false : target` in the source.
    fn from(target: Option<T>) -> Self {
        target.map_or(Given::No, Into::into)
    }
}

#[derive(Clone, Default, PartialEq)]
struct Props {
    tag: &'static str,
    from: Given,
    to: Given,
    leave: Given,
    hover: Given,
    press: Given,
    tween: Option<Transition>,
    style: Style,
    children: Node,
}

#[doc(hidden)]
pub struct AnimeBuilder<T> {
    props: Props,
    attrs: Attrs,
    tag: PhantomData<T>,
}
impl<T: AnimeTag> Default for AnimeBuilder<T> {
    fn default() -> Self {
        Self { props: Props { tag: T::TAG, ..Props::default() }, attrs: Attrs::new(), tag: PhantomData }
    }
}
macro_rules! targets {
    ($($name:ident)*) => {$(
        pub fn $name(mut self, target: impl Into<Given>) -> Self {
            self.props.$name = target.into();
            self
        }
    )*};
}
impl<T: AnimeTag> AnimeBuilder<T> {
    targets! { from to leave hover press }
    pub fn tween(mut self, tween: impl Into<OrNone<Transition>>) -> Self {
        self.props.tween = tween.into().0;
        self
    }
    pub fn style(mut self, style: impl Into<Style>) -> Self {
        self.props.style = style.into();
        self
    }
    pub fn children<M>(mut self, children: impl IntoProp<Node, M>) -> Self {
        self.props.children = children.into_prop();
        self
    }
    #[doc(hidden)]
    pub fn more(mut self, add: impl FnOnce(Attrs) -> Attrs) -> Self {
        self.attrs = add(self.attrs);
        self
    }
    #[doc(hidden)]
    pub fn node(self, key: Option<Str>) -> Node {
        Node::component(T::DEF, key, Rc::new(self.props), self.attrs)
    }
}
impl<T: AnimeTag> TakesAttrs for AnimeBuilder<T> {
    fn attrs_mut(&mut self) -> &mut Attrs {
        &mut self.attrs
    }
}

#[doc(hidden)]
pub trait AnimeTag: view::Component {
    const TAG: &'static str;
}

/// `createAnimeFlxElement`: `anime_element! { BadgeSurface "flx-ui-mention-badge-surface" }`.
///
/// Such an element goes from `from` to `to` with `tween`, to `hover` and `press` while it is, and to `leave`
/// when its `AnimePresence` lets it go. Names as in [`anime`]; `height` and `width` may be `"auto"`.
#[macro_export]
macro_rules! anime_element {
    ($($(#[$about:meta])* $vis:vis $name:ident $tag:literal)*) => {$(
        $(#[$about])*
        $vis struct $name;
        impl $crate::motion::AnimeTag for $name {
            const TAG: &'static str = $tag;
        }
        impl ::view::Component for $name {
            type Builder = $crate::motion::AnimeBuilder<$name>;
            const REQUIRED: &'static [&'static str] = &[];
            const DEF: &'static ::view::ComponentDef = {
                static DEF: ::view::ComponentDef =
                    ::view::ComponentDef { name: $tag, render: $crate::motion::render_anime, same: $crate::motion::same_anime };
                &DEF
            };
        }
    )*};
}
anime_element! {
    /// See [`anime_element!`](crate::anime_element).
    pub AnimeButton "button"
    /// See [`anime_element!`](crate::anime_element).
    pub AnimeSpan "span"
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Enter,
    Exit,
    Hover,
    Press,
}
/// What moves now, to do nothing when the same is asked for again.
#[derive(Clone, PartialEq)]
struct Key {
    phase: Phase,
    target: Target,
    tween: Option<Transition>,
    base: Option<Str>,
}

#[derive(Default)]
struct Owner {
    element: RefCell<Option<HtmlElement>>,
    active: RefCell<Option<Key>>,
    run: RefCell<Option<Anime>>,
    leaving: RefCell<Option<Rc<Leaving>>>,
    mounted: Cell<bool>,
}

/// Writes values as they are given, without a movement.
fn assign<'a>(element: &HtmlElement, values: impl Iterator<Item = (&'a Str, Val)> + Clone, base: Option<&Str>) {
    let style = element.style();
    let is_part = |name: &str| TRANSFORMS.contains(&name);
    for (name, value) in values.clone().filter(|(name, _)| !is_part(name)) {
        let value = match value {
            Val::Num(number) => number.to_string().into(),
            Val::Text(text) => text,
            Val::Frames(_) => continue,
        };
        let _ = style.set_property(&css::kebab(name), &value);
    }
    let mut transform: Vec<String> = base.iter().map(|base| base.to_string()).collect();
    for part in TRANSFORMS {
        let value = values.clone().find(|(name, _)| &***name == part).map(|(_, value)| value);
        transform.extend(match value {
            Some(Val::Num(number)) if part.starts_with("translate") => Some(format!("{part}({number}px)")),
            Some(Val::Num(number)) if part.starts_with("rotate") => Some(format!("{part}({number}deg)")),
            Some(Val::Num(number)) => Some(format!("{part}({number})")),
            Some(Val::Text(text)) => Some(format!("{part}({text})")),
            _ => None,
        });
    }
    if !transform.is_empty() {
        let _ = style.set_property("transform", &transform.join(" "));
    }
}
fn assign_target(element: &HtmlElement, target: &Target, base: Option<&Str>) {
    assign(element, target.values.iter().map(|(name, value)| (name, value.clone())), base);
}

fn measure_auto(element: &HtmlElement, name: &str) -> f64 {
    let style = element.style();
    let was = style.get_property_value(name).unwrap_or_default();
    let _ = style.set_property(name, "auto");
    let rect = element.get_bounding_client_rect();
    let _ = style.set_property(name, &was);
    if name == "height" { rect.height() } else { rect.width() }
}

impl Owner {
    fn is(&self, key: &Key) -> bool {
        self.active.borrow().as_ref() == Some(key)
    }
    fn stop(&self) {
        let run = self.run.take();
        self.active.replace(None);
        if let Some(run) = run {
            run.cancel();
        }
    }
    fn release(&self) {
        let leaving = self.leaving.take();
        if let Some(leaving) = leaving {
            leaving.done();
        }
    }
    fn start(&self, key: Key, complete: Option<Rc<Leaving>>) {
        let Some(element) = self.element.borrow().clone().filter(|_| !self.is(&key)) else { return };
        if key.phase != Phase::Exit {
            self.release();
        }
        self.stop();
        let tween = key.target.transition.clone().or_else(|| key.tween.clone()).unwrap_or_default();
        let mut target = Target { values: key.target.values.clone(), transition: None };
        self.active.replace(Some(key));
        let is_auto = |name: &&str| matches!(target.get(name), Some(Val::Text(text)) if &**text == "auto");
        let auto: Vec<&str> = ["height", "width"].into_iter().filter(is_auto).collect();
        for name in &auto {
            let size = Val::from(format!("{}px", measure_auto(&element, name)));
            if let Some((_, value)) = Rc::make_mut(&mut target.values).iter_mut().find(|(known, _)| **known == **name) {
                *value = size;
            }
        }
        let run = anime(&element, &target, &tween).on_complete(move || {
            for name in auto {
                let _ = element.style().set_property(name, "auto");
            }
            if let Some(leaving) = complete {
                leaving.done();
            }
        });
        self.run.replace(Some(run));
    }
}

#[doc(hidden)]
pub fn same(a: &dyn Any, b: &dyn Any) -> bool {
    a.downcast_ref::<Props>() == b.downcast_ref::<Props>()
}

#[doc(hidden)]
pub fn render(props: &dyn Any, rest: &Attrs) -> Node {
    let Some(props) = props.downcast_ref::<Props>() else { return Node::Empty };
    let presence = use_context(&PRESENCE);
    let element = use_ref(|| None::<HtmlElement>);
    let owner = use_memo((), Rc::<Owner>::default);
    let base = props.style.get("transform").cloned();
    let key = {
        let (tween, base) = (props.tween.clone(), base.clone());
        Rc::new(move |phase: Phase, target: &Target| Key { phase, target: target.clone(), tween: tween.clone(), base: base.clone() })
    };

    use_layout_effect((), with!((owner) move || {
        owner.element.replace(element.get());
        move || {
            owner.stop();
            owner.release();
        }
    }));
    use_layout_effect((props.style.clone(), base.clone()), {
        let (style, base) = (props.style.clone(), base.clone());
        move || {
            if let Some(element) = element.get() {
                assign(&element, style.iter().map(|(name, value)| (name, Val::Text(value.clone()))), base.as_ref());
            }
        }
    });
    use_layout_effect(Always, {
        let (owner, key, props) = (owner.clone(), key.clone(), props.clone());
        move || {
            let Some(element) = element.get() else { return };
            if let Some(presence) = presence.as_ref().filter(|presence| !presence.is_present) {
                let Some(leave) = props.leave.target() else {
                    owner.stop();
                    let was = owner.leaving.replace(Some(Rc::new(presence.register())));
                    if let Some(was) = was {
                        was.done();
                    }
                    owner.release();
                    return;
                };
                let key = key(Phase::Exit, leave);
                if owner.is(&key) {
                    return;
                }
                let leaving = Rc::new(presence.register());
                let was = owner.leaving.replace(Some(leaving.clone()));
                if let Some(was) = was {
                    was.done();
                }
                return owner.start(key, Some(leaving));
            }
            owner.release();
            let to = props.to.target();
            if !owner.mounted.replace(true) {
                let is_settled = props.from == Given::No || presence.is_some_and(|presence| !presence.enter_on_mount);
                match (to, props.from.target()) {
                    (Some(to), _) if is_settled => {
                        assign_target(&element, to, base.as_ref());
                        owner.active.replace(Some(key(Phase::Enter, to)));
                        return;
                    }
                    (_, Some(from)) if !is_settled => assign_target(&element, from, base.as_ref()),
                    _ => {}
                }
            }
            match to {
                Some(to) => owner.start(key(Phase::Enter, to), None),
                None => owner.stop(),
            }
        }
    });

    let go = |phase: Phase, given: &Given| {
        let (owner, key, target) = (owner.clone(), key.clone(), given.target().cloned());
        move || if let Some(target) = &target { owner.start(key(phase, target), None) }
    };
    let ours = Attrs::new()
        .on("mouseenter", go(Phase::Hover, &props.hover))
        .on("mouseleave", go(Phase::Enter, &props.to))
        .on("pointerdown", go(Phase::Press, &props.press))
        .on("pointerup", go(Phase::Enter, &props.to))
        .on("pointercancel", go(Phase::Enter, &props.to));
    let plain = props.style.iter().filter(|(name, _)| !TRANSFORMS.contains(&&**name));
    let plain = plain.fold(Style::new(), |style, (name, value)| style.with(name.clone(), value));
    let mut attrs = rest.clone().chain(ours);
    if props.tag.starts_with("flx-") {
        let class = cx!["flx-element", attrs.text("class")];
        attrs = attrs.set("class", class);
    }
    Node::element(props.tag, None, attrs.set("style", plain).refer(element), vec![props.children.clone()])
}
