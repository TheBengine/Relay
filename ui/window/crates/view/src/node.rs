// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a component answers: a description of what should be on the page.

use crate::attrs::{Attr, Attrs};
use crate::context::ContextValue;
use crate::text::Str;
use std::any::Any;
use std::rc::Rc;

/// The counterpart of a React element (or text, or nothing).
#[derive(Clone, Default)]
pub enum Node {
    /// Nothing is shown, but the place counts: siblings after it keep their state.
    #[default]
    Empty,
    Text(Str),
    Element(Rc<ElementNode>),
    Component(Rc<ComponentNode>),
    Fragment(Rc<FragmentNode>),
    Portal(Rc<PortalNode>),
    Provider(Rc<ProviderNode>),
}

pub struct ElementNode {
    pub tag: &'static str,
    pub key: Option<Str>,
    pub attrs: Attrs,
    pub children: Vec<Node>,
}

pub struct ComponentNode {
    pub(crate) def: &'static ComponentDef,
    pub(crate) key: Option<Str>,
    pub(crate) props: Rc<dyn Any>,
    /// Attributes the props do not name (`data-flx`, `aria-*`, what a wrapper
    /// added). They reach the component as its `#[rest]` parameter.
    pub(crate) rest: Attrs,
    pub(crate) about: &'static About,
}

/// What a wrapper may want to know of a component it was given; written by `#[component]`.
#[doc(hidden)]
pub struct About {
    pub children: fn(&dyn Any) -> Node,
    pub disabled: fn(&dyn Any) -> bool,
    pub takes_rest: bool,
}
static NOTHING_KNOWN: About = About { children: |_| Node::Empty, disabled: |_| false, takes_rest: true };

pub struct FragmentNode {
    pub(crate) key: Option<Str>,
    pub(crate) children: Vec<Node>,
}
impl FragmentNode {
    pub fn children(&self) -> &[Node] {
        &self.children
    }
}

pub struct PortalNode {
    pub(crate) key: Option<Str>,
    pub(crate) into: web_sys::Element,
    pub(crate) children: Node,
}

pub struct ProviderNode {
    pub(crate) key: Option<Str>,
    pub(crate) value: ContextValue,
    pub(crate) children: Node,
}

/// Made by `#[component]`, one per component.
pub struct ComponentDef {
    pub name: &'static str,
    pub render: fn(&dyn Any, &Attrs) -> Node,
    pub same: fn(&dyn Any, &dyn Any) -> bool,
}

/// Implemented by `#[component]`; what `<Name .../>` in `jsx!` needs.
pub trait Component: 'static {
    type Builder: Default;
    const REQUIRED: &'static [&'static str];
    const DEF: &'static ComponentDef;
}

/// For `jsx!`: every name of `needed` must be among `given`.
#[doc(hidden)]
pub const fn has_all(needed: &[&str], given: &[&str]) -> bool {
    let mut n = 0;
    while n < needed.len() {
        let mut g = 0;
        let mut found = false;
        while g < given.len() {
            if same_text(needed[n], given[g]) {
                found = true;
            }
            g += 1;
        }
        if !found {
            return false;
        }
        n += 1;
    }
    true
}

const fn same_text(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

impl Node {
    pub fn element(tag: &'static str, key: Option<Str>, attrs: Attrs, children: Vec<Node>) -> Self {
        Node::Element(Rc::new(ElementNode { tag, key, attrs, children }))
    }

    #[doc(hidden)]
    pub fn component(
        def: &'static ComponentDef,
        key: Option<Str>,
        props: Rc<dyn Any>,
        rest: Attrs,
    ) -> Self {
        Self::component_about(def, key, props, rest, &NOTHING_KNOWN)
    }

    #[doc(hidden)]
    pub fn component_about(
        def: &'static ComponentDef,
        key: Option<Str>,
        props: Rc<dyn Any>,
        rest: Attrs,
        about: &'static About,
    ) -> Self {
        Node::Component(Rc::new(ComponentNode { def, key, props, rest, about }))
    }

    /// `node.props.children`.
    pub fn children(&self) -> Node {
        match self {
            Node::Element(node) => Node::fragment(node.children.clone()),
            Node::Component(node) => (node.about.children)(&*node.props),
            Node::Fragment(node) => Node::fragment(node.children.clone()),
            Node::Provider(node) => node.children.clone(),
            _ => Node::Empty,
        }
    }

    /// `node.props.disabled || node.props['aria-disabled']`.
    pub fn is_disabled(&self) -> bool {
        let attrs = self.attrs();
        let is = |name| matches!(attrs.get(name), Some(Attr::Bool(true) | Attr::Text(_))) && attrs.text(name).as_deref() != Some("");
        is("disabled") || is("aria-disabled") || matches!(self, Node::Component(node) if (node.about.disabled)(&*node.props))
    }

    /// Whether a `ref` and handlers given with [`Node::with_attrs`] get anywhere: not for
    /// text, and not for a component without a `#[rest]` parameter (one without `forwardRef`).
    pub fn takes_attrs(&self) -> bool {
        match self {
            Node::Element(_) => true,
            Node::Component(node) => node.about.takes_rest,
            _ => false,
        }
    }

    pub fn fragment(children: Vec<Node>) -> Self {
        Self::keyed_fragment(None, children)
    }

    pub fn keyed_fragment(key: Option<Str>, children: Vec<Node>) -> Self {
        Node::Fragment(Rc::new(FragmentNode { key, children }))
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Node::Empty)
    }

    /// `child.type === C`.
    pub fn is<C: Component>(&self) -> bool {
        matches!(self, Node::Component(node) if std::ptr::eq(node.def, C::DEF))
    }

    /// Another making of the same component with equal props; `==` asks for the very same node.
    pub fn is_like(&self, other: &Node) -> bool {
        match (self, other) {
            (Node::Component(a), Node::Component(b)) => std::ptr::eq(a.def, b.def) && (a.def.same)(&*a.props, &*b.props),
            _ => false,
        }
    }

    /// The texts of it, those in elements too: `textContent` before it is on the page.
    /// What a component would show is not known.
    pub fn text(&self) -> String {
        match self {
            Node::Text(text) => text.to_string(),
            Node::Element(node) => node.children.iter().map(Node::text).collect(),
            Node::Fragment(node) => node.children.iter().map(Node::text).collect(),
            _ => String::new(),
        }
    }

    pub fn key(&self) -> Option<&Str> {
        match self {
            Node::Empty | Node::Text(_) => None,
            Node::Element(node) => node.key.as_ref(),
            Node::Component(node) => node.key.as_ref(),
            Node::Fragment(node) => node.key.as_ref(),
            Node::Portal(node) => node.key.as_ref(),
            Node::Provider(node) => node.key.as_ref(),
        }
    }

    /// The attributes this node was given; none for text, fragments and portals.
    pub fn attrs(&self) -> Attrs {
        match self {
            Node::Element(node) => node.attrs.clone(),
            Node::Component(node) => node.rest.clone(),
            _ => Attrs::new(),
        }
    }

    /// `React.cloneElement(node, more)`: `more` wins, except that every `ref` is kept.
    /// Handlers of the node are replaced, as in React; to run both, call the
    /// node's own (`node.attrs().handler("click")`) from yours.
    /// On a component the attributes arrive in its `#[rest]` parameter.
    pub fn with_attrs(&self, more: Attrs) -> Node {
        self.with_own_attrs(self.attrs().merge(more))
    }

    /// With these attributes in place of its own, for who began from [`Node::attrs`]: a handler added
    /// with [`Attrs::also_on`] would run twice if it were merged with itself.
    pub fn with_own_attrs(&self, attrs: Attrs) -> Node {
        match self {
            Node::Element(node) => Node::Element(Rc::new(ElementNode {
                tag: node.tag,
                key: node.key.clone(),
                attrs,
                children: node.children.clone(),
            })),
            Node::Component(node) => Node::Component(Rc::new(ComponentNode {
                def: node.def,
                key: node.key.clone(),
                props: node.props.clone(),
                rest: attrs,
                about: node.about,
            })),
            other => other.clone(),
        }
    }

    /// The only child of a fragment with one child, else the node itself: `Children.only`.
    pub fn only(&self) -> Node {
        match self {
            Node::Fragment(node) => {
                let mut shown = node.children.iter().filter(|child| !child.is_empty());
                match (shown.next(), shown.next()) {
                    (Some(child), None) => child.only(),
                    _ => self.clone(),
                }
            }
            other => other.clone(),
        }
    }

    /// `Children.toArray`: fragments are opened, empty places left out.
    pub fn to_vec(&self) -> Vec<Node> {
        match self {
            Node::Empty => Vec::new(),
            Node::Fragment(node) => node.children.iter().flat_map(Node::to_vec).collect(),
            other => vec![other.clone()],
        }
    }

    /// Same kind of thing in the same place: keep it and patch, else replace.
    pub(crate) fn fits(&self, other: &Node) -> bool {
        self.key() == other.key()
            && match (self, other) {
                (Node::Empty, Node::Empty) | (Node::Text(_), Node::Text(_)) => true,
                (Node::Element(a), Node::Element(b)) => a.tag == b.tag,
                (Node::Component(a), Node::Component(b)) => std::ptr::eq(a.def, b.def),
                (Node::Fragment(_), Node::Fragment(_)) => true,
                (Node::Portal(a), Node::Portal(b)) => a.into == b.into,
                (Node::Provider(a), Node::Provider(b)) => a.value.context == b.value.context,
                _ => false,
            }
    }

    pub(crate) fn is_same(&self, other: &Node) -> bool {
        match (self, other) {
            (Node::Empty, Node::Empty) => true,
            (Node::Text(a), Node::Text(b)) => a == b,
            (Node::Element(a), Node::Element(b)) => Rc::ptr_eq(a, b),
            (Node::Component(a), Node::Component(b)) => Rc::ptr_eq(a, b),
            (Node::Fragment(a), Node::Fragment(b)) => {
                Rc::ptr_eq(a, b) || (a.children.is_empty() && b.children.is_empty() && a.key == b.key)
            }
            (Node::Portal(a), Node::Portal(b)) => Rc::ptr_eq(a, b),
            (Node::Provider(a), Node::Provider(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// As a prop: the same description, not an equal looking one.
impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        self.is_same(other)
    }
}

/// `createPortal(children, into)`.
pub fn portal(children: impl IntoNode, into: &web_sys::Element) -> Node {
    Node::Portal(Rc::new(PortalNode { key: None, into: into.clone(), children: children.into_node() }))
}

/// What may stand between tags in `jsx!`.
pub trait IntoNode {
    fn into_node(self) -> Node;
}

impl IntoNode for Node {
    fn into_node(self) -> Node {
        self
    }
}
impl IntoNode for &Node {
    fn into_node(self) -> Node {
        self.clone()
    }
}
impl IntoNode for () {
    fn into_node(self) -> Node {
        Node::Empty
    }
}
impl IntoNode for Str {
    fn into_node(self) -> Node {
        // React makes no text node for empty text.
        if self.is_empty() { Node::Empty } else { Node::Text(self) }
    }
}
impl IntoNode for &Str {
    fn into_node(self) -> Node {
        self.clone().into_node()
    }
}
impl IntoNode for &'static str {
    fn into_node(self) -> Node {
        Str::from(self).into_node()
    }
}
impl IntoNode for String {
    fn into_node(self) -> Node {
        Str::from(self).into_node()
    }
}
impl IntoNode for &String {
    fn into_node(self) -> Node {
        Str::from(self).into_node()
    }
}
impl<T: IntoNode> IntoNode for Option<T> {
    fn into_node(self) -> Node {
        self.map_or(Node::Empty, T::into_node)
    }
}
impl<T: IntoNode> IntoNode for Vec<T> {
    fn into_node(self) -> Node {
        Node::fragment(self.into_iter().map(T::into_node).collect())
    }
}
macro_rules! numbers {
    ($($ty:ty)*) => {$(
        impl IntoNode for $ty {
            fn into_node(self) -> Node { Node::Text(self.to_string().into()) }
        }
    )*};
}
numbers!(i32 i64 u32 u64 usize isize f64 f32 u8 u16);
