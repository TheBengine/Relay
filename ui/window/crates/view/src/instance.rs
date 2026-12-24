// SPDX-License-Identifier: AGPL-3.0-or-later

//! The tree of what is on the page, and how a new description is applied to it.

use crate::attrs::{Attr, Attrs, Handler, RefTarget, Style};
use crate::dom;
use crate::events;
use crate::hooks::Hook;
use crate::make;
use crate::node::{ComponentNode, ElementNode, Node};
use crate::schedule::{self, Waiting, When};
use crate::text::Str;
use rustc_hash::FxHashMap;
use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use wasm_bindgen::{intern, JsCast};
use web_sys::Element;

/// Finds the DOM node to insert before; only asked when something is inserted.
type Before<'a> = &'a dyn Fn() -> Option<web_sys::Node>;

pub(crate) struct Instance {
    parent: Option<Weak<Instance>>,
    depth: u32,
    node: RefCell<Node>,
    children: RefCell<Vec<Rc<Instance>>>,
    /// The element or text of this place, if it is one.
    dom: Option<web_sys::Node>,
    /// Set once a handler needs to find this instance from its element.
    id: Cell<u32>,
    svg: bool,
    component: Option<ComponentState>,
    /// The value of a provider; told to readers when it changes.
    provided: Option<rx::Obs<ProvidedValue>>,
    /// The refs that know of this element now.
    told: RefCell<Vec<RefTarget>>,
}

#[derive(Clone)]
struct ProvidedValue(Rc<dyn Any>);

pub(crate) struct ComponentState {
    observer: OnceCell<rx::Observer>,
    pub hooks: RefCell<Vec<Hook>>,
    pub next_hook: Cell<usize>,
    /// Where each hook was called in the first render, and how many there were.
    #[cfg(debug_assertions)]
    pub called_at: RefCell<Vec<&'static std::panic::Location<'static>>>,
    #[cfg(debug_assertions)]
    pub first_count: Cell<Option<usize>>,
    #[cfg(debug_assertions)]
    pub is_told: Cell<bool>,
    /// Effects this render asked for: hook number, when it runs.
    pub asked: RefCell<Vec<(usize, When)>>,
    dirty: Cell<bool>,
    alive: Cell<bool>,
}

thread_local! {
    static BY_ID: RefCell<FxHashMap<u32, Weak<Instance>>> = RefCell::default();
    static NEXT_ID: Cell<u32> = const { Cell::new(1) };
    static RENDERING: RefCell<Vec<Rc<Instance>>> = RefCell::default();
}

pub(crate) fn by_id(id: u32) -> Option<Rc<Instance>> {
    if id == 0 {
        return None;
    }
    BY_ID.with(|known| known.borrow().get(&id).and_then(Weak::upgrade))
}

fn next_id() -> u32 {
    NEXT_ID.with(|next| next.replace(next.get().wrapping_add(1).max(1)))
}

/// The component that is rendering now.
pub(crate) fn current() -> Rc<Instance> {
    RENDERING.with(|stack| stack.borrow().last().cloned()).expect("hooks are used while a component renders")
}

impl Drop for Instance {
    fn drop(&mut self) {
        let id = self.id.get();
        if id != 0 {
            let _ = BY_ID.try_with(|known| known.borrow_mut().remove(&id));
        }
    }
}

impl Instance {
    pub fn parent(&self) -> Option<Rc<Instance>> {
        self.parent.as_ref()?.upgrade()
    }
    pub fn depth(&self) -> u32 {
        self.depth
    }
    pub fn element(&self) -> Option<Element> {
        self.dom.as_ref()?.dyn_ref::<Element>().cloned()
    }
    pub fn component(&self) -> &ComponentState {
        self.component.as_ref().expect("only components have hooks")
    }
    pub fn is_dirty(&self) -> bool {
        self.component.as_ref().is_some_and(|c| c.dirty.get() && c.alive.get())
    }
    pub fn is_alive(&self) -> bool {
        self.component.as_ref().is_none_or(|c| c.alive.get())
    }
    pub fn name(&self) -> &'static str {
        match &*self.node.borrow() {
            Node::Component(node) => node.def.name,
            Node::Element(node) => node.tag,
            _ => "",
        }
    }

    pub fn handler(&self, name: &str) -> Option<Handler> {
        match &*self.node.borrow() {
            Node::Element(node) => node.attrs.handler_named(name),
            _ => None,
        }
    }

    pub fn is_disabled(&self) -> bool {
        match &*self.node.borrow() {
            Node::Element(node) => {
                matches!(node.tag, "button" | "input" | "select" | "textarea")
                    && matches!(node.attrs.get("disabled"), Some(Attr::Bool(true) | Attr::Text(_)))
            }
            _ => false,
        }
    }

    pub fn restore_control(&self) {
        let (Node::Element(node), Some(element)) = (self.node.borrow().clone(), self.element()) else { return };
        for (name, value) in node.attrs.list() {
            if matches!(name.as_str(), "value" | "checked") {
                write_attr(&element, name, value, None);
            }
        }
    }

    /// The nearest provider of a context above this place.
    pub fn provider(&self, context: usize) -> Option<Rc<Instance>> {
        let mut at = self.parent();
        while let Some(instance) = at {
            if matches!(&*instance.node.borrow(), Node::Provider(node) if node.value.context == context) {
                return Some(instance);
            }
            at = instance.parent();
        }
        None
    }

    pub fn provided_value(&self) -> Rc<dyn Any> {
        self.provided.as_ref().expect("asked of a provider").get().0
    }

    // ---- making ----

    fn mount(node: Node, parent: &Rc<Instance>, host: &web_sys::Node, before: Before, svg: bool) -> Rc<Instance> {
        let (mut svg, mut dom, mut id, mut component, mut provided) = (svg, None, 0, None, None);
        match &node {
            Node::Text(text) => dom = Some(make::text_into(host, before().as_ref(), text).into()),
            Node::Element(node) => {
                svg |= node.tag == "svg";
                let is_told = |(name, value): &(Str, Attr)| matches!(value, Attr::On(_)) || matches!(name.as_str(), "value" | "checked");
                if node.attrs.list().iter().any(is_told) || parent.leads_to_portal() {
                    id = next_id();
                }
                let plain = node.attrs.list().iter().filter(|(name, value)| is_plain(name, value));
                dom = Some(make::element(node.tag, svg, id, plain.map(|(name, value)| (name, value))).into());
            }
            Node::Component(_) => {
                component = Some(ComponentState {
                    observer: OnceCell::new(),
                    hooks: RefCell::default(),
                    next_hook: Cell::new(0),
                    #[cfg(debug_assertions)]
                    called_at: RefCell::default(),
                    #[cfg(debug_assertions)]
                    first_count: Cell::new(None),
                    #[cfg(debug_assertions)]
                    is_told: Cell::new(false),
                    asked: RefCell::default(),
                    dirty: Cell::new(false),
                    alive: Cell::new(true),
                });
            }
            Node::Provider(node) => provided = Some(rx::Obs::new(ProvidedValue(node.value.value.clone()))),
            _ => {}
        }
        let instance = Rc::new(Instance {
            parent: Some(Rc::downgrade(parent)),
            depth: parent.depth + 1,
            node: RefCell::new(node.clone()),
            children: RefCell::default(),
            dom,
            id: Cell::new(id),
            svg,
            component,
            provided,
            told: RefCell::default(),
        });
        match &node {
            Node::Empty | Node::Text(_) => {}
            Node::Element(node) => {
                let element = instance.element().expect("made above");
                if id != 0 {
                    BY_ID.with(|known| known.borrow_mut().insert(id, Rc::downgrade(&instance)));
                }
                instance.first_attrs(&element, &node.attrs);
                if matches!(node.tag, "input" | "textarea") {
                    if let Some(Attr::Bool(true)) = node.attrs.get("checked") {
                        // Only what it starts with becomes the attribute.
                        dom::set_property(&element, "defaultChecked", &true.into());
                    }
                    events::field_made(&element);
                }
                instance.apply_children(&node.children, &element, &|| None, instance.svg_inside());
                if node.tag == "select" {
                    // The options were not there yet when it was written first.
                    instance.restore_control();
                }
                insert(host, &element, before);
                instance.change_refs(node.attrs.refs());
            }
            Node::Component(node) => {
                let weak = Rc::downgrade(&instance);
                let state = instance.component();
                let observer = rx::Observer::new(move || {
                    if let Some(instance) = weak.upgrade() {
                        instance.mark_dirty();
                    }
                });
                let _ = state.observer.set(observer);
                instance.render(node, host, before);
            }
            Node::Fragment(node) => instance.apply_children(&node.children, host, before, svg),
            Node::Provider(node) => instance.apply_children(std::slice::from_ref(&node.children), host, before, svg),
            Node::Portal(node) => {
                events::portal_opened(&node.into);
                instance.apply_children(std::slice::from_ref(&node.children), &node.into, &|| None, false)
            }
        }
        instance
    }

    pub fn mark_dirty(self: &Rc<Self>) {
        let state = self.component();
        if state.alive.get() && !state.dirty.replace(true) {
            schedule::mark_dirty(Rc::downgrade(self));
        }
    }

    fn svg_inside(&self) -> bool {
        self.svg && !matches!(&*self.node.borrow(), Node::Element(node) if node.tag == "foreignObject")
    }

    /// Lets events find their way from the element to this instance.
    fn identify(self: &Rc<Self>, element: &Element) {
        if self.id.get() == 0 {
            let id = next_id();
            self.id.set(id);
            BY_ID.with(|known| known.borrow_mut().insert(id, Rc::downgrade(self)));
            dom::tag(element, id);
        }
    }

    fn write(self: &Rc<Self>, element: &Element, name: &Str, value: &Attr, old: Option<&Attr>) {
        match value {
            Attr::On(_) => {
                self.identify(element);
                if !matches!(old, Some(Attr::On(_))) {
                    events::needed(element, name);
                }
            }
            Attr::Refs(_) => {}
            _ => {
                if matches!(name.as_str(), "value" | "checked") {
                    // Needed to put a controlled value back after typing.
                    self.identify(element);
                }
                write_attr(element, name, value, old);
            }
        }
    }

    /// Refs that went hear so now; new ones wait for their turn among the
    /// layout effects, when the element stands on the page and can be measured.
    fn change_refs(self: &Rc<Self>, new: &[RefTarget]) {
        if new.is_empty() && self.told.borrow().is_empty() {
            return;
        }
        let has = |list: &[RefTarget], target: &RefTarget| list.iter().any(|known| known.id == target.id);
        let (kept, gone): (Vec<_>, Vec<_>) = self.told.take().into_iter().partition(|target| has(new, target));
        if new.iter().any(|target| !has(&kept, target)) {
            schedule::wait_layout(vec![(Rc::downgrade(self), schedule::REFS)]);
        }
        *self.told.borrow_mut() = kept;
        gone.iter().for_each(|target| (target.tell)(None));
    }

    pub fn attach_refs(&self) {
        let (Node::Element(node), Some(element)) = (self.node.borrow().clone(), self.element()) else { return };
        for target in node.attrs.refs() {
            let known = self.told.borrow().iter().any(|known| known.id == target.id);
            if !known {
                self.told.borrow_mut().push(target.clone());
                rx::untracked(|| (target.tell)(Some(&element)));
            }
        }
    }

    // ---- rendering ----

    fn render(self: &Rc<Self>, node: &Rc<ComponentNode>, host: &web_sys::Node, before: Before) {
        let state = self.component();
        state.dirty.set(false);
        state.next_hook.set(0);
        RENDERING.with(|stack| stack.borrow_mut().push(self.clone()));
        let observer = state.observer.get().expect("set when made");
        let shown = observer.run(|| (node.def.render)(&*node.props, &node.rest));
        RENDERING.with(|stack| stack.borrow_mut().pop());
        #[cfg(debug_assertions)]
        crate::hooks::rendered(self);
        self.apply_children(std::slice::from_ref(&shown), host, before, self.svg);
        // Children first: theirs were put in line while they were made.
        let asked = state.asked.take();
        if !asked.is_empty() {
            let pick = |when: When| -> Vec<Waiting> {
                asked.iter().filter(|(_, w)| *w == when).map(|(hook, _)| (Rc::downgrade(self), *hook)).collect()
            };
            let (insertion, layout, passive) = (pick(When::Insertion), pick(When::Layout), pick(When::Passive));
            if !insertion.is_empty() {
                schedule::wait_insertion(insertion);
            }
            if !layout.is_empty() {
                schedule::wait_layout(layout);
            }
            if !passive.is_empty() {
                schedule::wait_passive(passive);
            }
        }
    }

    /// Something it read changed.
    pub fn render_again(self: &Rc<Self>) {
        let Node::Component(node) = self.node.borrow().clone() else { return };
        let host = self.host();
        self.render(&node, &host, &|| self.next_dom());
    }

    /// The element this place's DOM nodes are children of.
    fn host(&self) -> web_sys::Node {
        let mut at = self.parent();
        while let Some(instance) = at {
            if let Some(dom) = &instance.dom {
                return dom.clone();
            }
            if let Node::Portal(node) = &*instance.node.borrow() {
                return node.into.clone().into();
            }
            at = instance.parent();
        }
        unreachable!("the root has an element")
    }

    /// What is drawn here stands directly in a portal, whatever components lie between.
    fn leads_to_portal(self: &Rc<Self>) -> bool {
        let up = |instance: &Rc<Self>| instance.parent().filter(|_| !matches!(&*instance.node.borrow(), Node::Portal(_)));
        let mut way = std::iter::successors(Some(self.clone()), up).take_while(|instance| instance.dom.is_none());
        way.any(|instance| matches!(&*instance.node.borrow(), Node::Portal(_)))
    }

    /// The DOM node right after this place, inside the same element.
    fn next_dom(self: &Rc<Self>) -> Option<web_sys::Node> {
        let mut at = self.clone();
        loop {
            let parent = at.parent()?;
            {
                let siblings = parent.children.borrow();
                let place = siblings.iter().position(|child| Rc::ptr_eq(child, &at))?;
                if let Some(found) = siblings[place + 1..].iter().find_map(|sibling| sibling.first_dom()) {
                    return Some(found);
                }
            }
            if parent.dom.is_some() || matches!(&*parent.node.borrow(), Node::Portal(_)) {
                return None;
            }
            at = parent;
        }
    }

    fn first_dom(&self) -> Option<web_sys::Node> {
        if let Some(dom) = &self.dom {
            return Some(dom.clone());
        }
        if matches!(&*self.node.borrow(), Node::Portal(_)) {
            return None;
        }
        self.children.borrow().iter().find_map(|child| child.first_dom())
    }

    /// Calls `f` for each DOM node that stands directly in the host element.
    fn each_dom(&self, f: &mut dyn FnMut(&web_sys::Node)) {
        if let Some(dom) = &self.dom {
            f(dom);
        } else if !matches!(&*self.node.borrow(), Node::Portal(_)) {
            for child in self.children.borrow().iter() {
                child.each_dom(f);
            }
        }
    }

    fn patch(self: &Rc<Self>, new: &Node, host: &web_sys::Node, before: Before) {
        let old = self.node.borrow().clone();
        if old.is_same(new) {
            // The same description. A component that is behind renders with the others.
            return;
        }
        *self.node.borrow_mut() = new.clone();
        match (&old, new) {
            (Node::Text(_), Node::Text(text)) => {
                self.dom.as_ref().expect("text has one").set_node_value(Some(text));
            }
            (Node::Element(old), Node::Element(new)) => self.patch_element(old, new),
            (Node::Component(old), Node::Component(new)) => {
                let same = (new.def.same)(&*old.props, &*new.props) && old.rest == new.rest;
                if !same || self.component().dirty.get() {
                    self.render(new, host, before);
                }
            }
            (Node::Fragment(_), Node::Fragment(new)) => {
                self.apply_children(&new.children, host, before, self.svg);
            }
            (Node::Provider(old), Node::Provider(new)) => {
                if !(new.value.same)(&*old.value.value, &*new.value.value) {
                    let value = ProvidedValue(new.value.value.clone());
                    self.provided.as_ref().expect("providers have one").set_always(value);
                }
                self.apply_children(std::slice::from_ref(&new.children), host, before, self.svg);
            }
            (Node::Portal(_), Node::Portal(new)) => {
                self.apply_children(std::slice::from_ref(&new.children), &new.into, &|| None, false);
            }
            _ => {}
        }
    }

    fn patch_element(self: &Rc<Self>, old: &Rc<ElementNode>, new: &Rc<ElementNode>) {
        let element = self.element().expect("an element has one");
        self.patch_attrs(&element, &old.attrs, &new.attrs);
        self.apply_children(&new.children, &element, &|| None, self.svg_inside());
        if new.tag == "select" {
            self.restore_control();
        }
        self.change_refs(new.attrs.refs());
    }

    /// What [`make::element`] has not written already.
    fn first_attrs(self: &Rc<Self>, element: &Element, attrs: &Attrs) {
        let rest = || attrs.list().iter().filter(|(name, value)| !is_plain(name, value) && !matches!(value, Attr::None));
        for (name, value) in rest().filter(|(name, _)| !is_held(name)) {
            self.write(element, name, value, None);
        }
        // As in `patch_attrs`.
        for (name, value) in rest().filter(|(name, _)| is_held(name)) {
            self.write(element, name, value, None);
        }
    }

    fn patch_attrs(self: &Rc<Self>, element: &Element, old: &Attrs, new: &Attrs) {
        for (name, value) in old.list() {
            if !matches!(value, Attr::On(_) | Attr::Refs(_) | Attr::None) && new.get(name).is_none() {
                write_attr(element, name, &Attr::None, Some(value));
            }
        }
        // What a field holds is written last: `type`, `min` and `max` decide what it takes.
        let mut held = Vec::new();
        for (place, (name, value)) in new.list().iter().enumerate() {
            // Most often the lists have the same names in the same order.
            let old = match old.list().get(place) {
                Some((known, value)) if known == name => Some(value),
                _ => old.get(name),
            };
            if is_held(name) && !matches!(value, Attr::None) {
                held.push((name, value, old));
            } else if old.is_none_or(|old| !old.is_same(value)) {
                self.write(element, name, value, old);
            }
        }
        for (name, value, old) in held {
            self.write(element, name, value, old);
        }
    }

    // ---- children ----

    fn apply_children(self: &Rc<Self>, new: &[Node], host: &web_sys::Node, before: Before, svg: bool) {
        let old = self.children.take();
        if old.is_empty() {
            let mut made = Vec::with_capacity(new.len());
            check_keys(new, self);
            for node in new {
                made.push(Self::mount(node.clone(), self, host, before, svg));
            }
            *self.children.borrow_mut() = made;
            return;
        }
        // Children are looked up by others (`next_dom`) while this runs, so they stay readable.
        *self.children.borrow_mut() = old.clone();
        let in_place = old.len() == new.len() && old.iter().zip(new).all(|(old, new)| old.node.borrow().fits(new));
        if in_place {
            for (place, node) in new.iter().enumerate() {
                let next = || old[place + 1..].iter().find_map(|child| child.first_dom()).or_else(before);
                old[place].patch(node, host, &next);
            }
            return;
        }
        check_keys(new, self);
        self.rearrange(old, new, host, before, svg);
    }

    /// React's way of matching: by key, or by place where there is no key;
    /// what comes later than something already kept is moved.
    fn rearrange(
        self: &Rc<Self>,
        old: Vec<Rc<Instance>>,
        new: &[Node],
        host: &web_sys::Node,
        before: Before,
        svg: bool,
    ) {
        let mut by_key: FxHashMap<Str, usize> = FxHashMap::default();
        for (place, child) in old.iter().enumerate() {
            if let Some(key) = child.node.borrow().key() {
                by_key.insert(key.clone(), place);
            }
        }
        let mut used = vec![false; old.len()];
        let mut last = 0;
        // For every new child: the old one it keeps, and whether that one can stay where it is.
        let plan: Vec<Option<(usize, bool)>> = new
            .iter()
            .enumerate()
            .map(|(place, node)| {
                let from = match node.key() {
                    Some(key) => by_key.get(key).copied(),
                    None => (place < old.len()).then_some(place),
                }?;
                if used[from] || !old[from].node.borrow().fits(node) {
                    return None;
                }
                used[from] = true;
                let stays = from >= last;
                last = last.max(from);
                Some((from, stays))
            })
            .collect();
        for (place, child) in old.iter().enumerate() {
            if !used[place] {
                child.unmount(true);
                schedule::drop_later(vec![child.clone()]);
            }
        }
        // Until the next new child that stays, everything is inserted before the same node.
        let found: RefCell<Option<(usize, Option<web_sys::Node>)>> = RefCell::new(None);
        let next = |place: usize| -> Option<web_sys::Node> {
            if let Some((until, node)) = &*found.borrow() {
                if place < *until {
                    return node.clone();
                }
            }
            let stays = plan[place + 1..].iter().enumerate().find_map(|(ahead, step)| match step {
                Some((from, true)) => old[*from].first_dom().map(|dom| (place + 1 + ahead, dom)),
                _ => None,
            });
            let (until, node) = match stays {
                Some((until, dom)) => (until, Some(dom)),
                None => (usize::MAX, before()),
            };
            *found.borrow_mut() = Some((until, node.clone()));
            node
        };
        let mut children = Vec::with_capacity(new.len());
        for (place, node) in new.iter().enumerate() {
            let before = || next(place);
            children.push(match plan[place] {
                Some((from, stays)) => {
                    let child = &old[from];
                    if !stays {
                        let at = next(place);
                        child.each_dom(&mut |dom| {
                            let _ = host.insert_before(dom, at.as_ref());
                        });
                    }
                    child.patch(node, host, &before);
                    child.clone()
                }
                None => Self::mount(node.clone(), self, host, &before, svg),
            });
        }
        *self.children.borrow_mut() = children;
    }

    // ---- going ----

    /// Tells effects and refs, then takes the DOM nodes away (`remove`: unless an element around them goes).
    pub(crate) fn unmount(self: &Rc<Self>, remove: bool) {
        if let Some(state) = &self.component {
            state.alive.set(false);
            if let Some(observer) = state.observer.get() {
                observer.stop();
            }
            let count = state.hooks.borrow().len();
            for place in 0..count {
                self.clean_effect(place);
            }
        }
        self.told.take().iter().for_each(|target| (target.tell)(None));
        let node = self.node.borrow().clone();
        let inside = match &node {
            Node::Element(_) => false,
            Node::Portal(_) => true,
            _ => remove,
        };
        let children = self.children.take();
        children.iter().for_each(|child| child.unmount(inside));
        schedule::drop_later(children);
        if let Node::Portal(node) = &node {
            events::portal_closed(&node.into);
        }
        if let (true, Some(dom)) = (remove, &self.dom) {
            if let Some(parent) = dom.parent_node() {
                let _ = parent.remove_child(dom);
            }
        }
        if let Some(state) = &self.component {
            for hook in state.hooks.take() {
                hook.release();
            }
        }
    }

    // ---- effects ----

    pub fn clean_effect(&self, place: usize) {
        let cleanup = match self.component().hooks.borrow_mut().get_mut(place) {
            Some(Hook::Effect(effect)) => effect.cleanup.take(),
            _ => None,
        };
        if let Some(cleanup) = cleanup {
            rx::untracked(cleanup);
        }
    }

    pub fn run_effect(&self, place: usize) {
        if !self.is_alive() {
            return;
        }
        let run = match self.component().hooks.borrow_mut().get_mut(place) {
            Some(Hook::Effect(effect)) => effect.run.take(),
            _ => None,
        };
        let Some(run) = run else { return };
        let cleanup = rx::untracked(run);
        if let Some(Hook::Effect(effect)) = self.component().hooks.borrow_mut().get_mut(place) {
            effect.cleanup = cleanup.0;
        }
    }
}

fn insert(host: &web_sys::Node, dom: &web_sys::Node, before: Before) {
    if host.insert_before(dom, before().as_ref()).is_err() {
        web_sys::console::error_1(&"view: could not insert a node".into());
    }
}

/// Two children with one key would share their state.
fn check_keys(nodes: &[Node], parent: &Rc<Instance>) {
    if !cfg!(debug_assertions) || nodes.len() < 2 {
        return;
    }
    let mut seen = rustc_hash::FxHashSet::default();
    for key in nodes.iter().filter_map(Node::key) {
        if !seen.insert(key) {
            let mut at = Some(parent.clone());
            let mut inside = "";
            while let Some(instance) = at.filter(|_| inside.is_empty()) {
                if instance.component.is_some() {
                    inside = instance.name();
                }
                at = instance.parent();
            }
            web_sys::console::error_1(&format!("two children with the key {key:?} in {inside}").into());
        }
    }
}

/// Written as it is, whatever the element.
fn is_plain(name: &str, value: &Attr) -> bool {
    let is_kept = match value {
        // Long ones, such as a picture written out in its address, are not worth keeping.
        Attr::Text(Str::Shared(text)) => text.len() <= 300,
        Attr::Text(_) | Attr::Bool(_) => true,
        _ => false,
    };
    is_kept && !is_held(name) && !matches!(name, "innerHTML" | "muted" | "autofocus")
}

/// What a field holds, or starts with.
fn is_held(name: &str) -> bool {
    matches!(name, "value" | "checked" | "default_value" | "default_checked")
}

/// Attributes that are there or not, whatever their value.
pub(crate) fn is_switch(name: &str) -> bool {
    matches!(
        name,
        "allowfullscreen" | "async" | "autofocus" | "autoplay" | "checked" | "controls" | "default" | "defer"
            | "disabled" | "disablepictureinpicture" | "disableremoteplayback" | "formnovalidate" | "hidden"
            | "inert" | "itemscope" | "loop" | "multiple" | "muted" | "nomodule" | "novalidate" | "open"
            | "playsinline" | "readonly" | "required" | "reversed" | "selected" | "download"
    )
}

fn write_attr(element: &Element, name: &str, value: &Attr, old: Option<&Attr>) {
    match (name, value) {
        ("style", Attr::Style(new)) => {
            let empty = Style::default();
            let old = match old {
                Some(Attr::Style(old)) => old,
                _ => &empty,
            };
            write_style(element, old, new);
            return;
        }
        ("innerHTML", Attr::Html(html)) => {
            element.set_inner_html(html);
            return;
        }
        ("innerHTML", _) => {
            element.set_inner_html("");
            return;
        }
        ("value", Attr::Text(text)) if dom::is_form_control(element) => {
            dom::set_value(element, text);
            return;
        }
        ("checked", Attr::Bool(value)) => {
            dom::set_checked(element, *value);
            return;
        }
        ("default_checked", Attr::Bool(value)) => {
            dom::set_property(element, "defaultChecked", &(*value).into());
            return;
        }
        ("default_value", Attr::Text(text)) if old.is_none() => {
            // The text the field starts with is its value, so writing goes on at the end.
            dom::set_value(element, text);
            return;
        }
        ("default_value", Attr::Text(text)) => {
            dom::set_default_value(element, text);
            return;
        }
        ("muted", Attr::Bool(value)) => {
            // As in React: a property only.
            dom::set_property(element, "muted", &(*value).into());
            return;
        }
        ("autofocus", Attr::Bool(value)) => {
            if *value && old.is_none() {
                let element = element.clone();
                // As in React: focused once it stands in the page, without an attribute.
                focus_later(element);
            }
            return;
        }
        _ => {}
    }
    let result = match value {
        Attr::Text(text) => match text {
            Str::Static(text) => element.set_attribute(intern(name), intern(text)),
            Str::Shared(text) => element.set_attribute(intern(name), text),
        },
        Attr::Bool(true) if is_switch(name) => element.set_attribute(intern(name), ""),
        Attr::Bool(false) if is_switch(name) => element.remove_attribute(name),
        Attr::Bool(value) => element.set_attribute(intern(name), if *value { "true" } else { "false" }),
        Attr::None => element.remove_attribute(name),
        _ => Ok(()),
    };
    if result.is_err() {
        web_sys::console::error_1(&format!("view: {name:?} is no attribute name").into());
    }
}

fn focus_later(element: Element) {
    let focus = wasm_bindgen::closure::Closure::once_into_js(move || {
        if let Some(element) = element.dyn_ref::<web_sys::HtmlElement>() {
            let _ = element.focus();
        }
    });
    dom::window().queue_microtask(focus.unchecked_ref());
}

fn write_style(element: &Element, old: &Style, new: &Style) {
    let style = if let Some(element) = element.dyn_ref::<web_sys::HtmlElement>() {
        element.style()
    } else if let Some(element) = element.dyn_ref::<web_sys::SvgElement>() {
        element.style()
    } else {
        return;
    };
    for (name, _) in old.0.iter() {
        if new.get(name).is_none() {
            let _ = style.remove_property(name);
        }
    }
    for (name, value) in new.0.iter() {
        if old.get(name) != Some(value) {
            let _ = match value.strip_suffix("!important") {
                Some(value) => style.set_property_with_priority(name, value.trim_end(), "important"),
                None => style.set_property(name, value),
            };
        }
    }
}

/// Something drawn into an element of the page. Dropping it leaves it there; `unmount` takes it away.
pub struct Root(Rc<Instance>);

impl Root {
    pub fn new(element: &Element) -> Self {
        dom::show_panics();
        Self(Rc::new(Instance {
            parent: None,
            depth: 0,
            node: RefCell::default(),
            children: RefCell::default(),
            dom: Some(element.clone().into()),
            id: Cell::new(0),
            svg: false,
            component: None,
            provided: None,
            told: RefCell::default(),
        }))
    }

    pub fn render(&self, node: impl crate::IntoNode) {
        let node = node.into_node();
        let element = self.0.element().expect("made with one");
        schedule::change_page(|| self.0.apply_children(std::slice::from_ref(&node), &element, &|| None, false));
        schedule::flush();
    }

    pub fn unmount(self) {
        self.render(Node::Empty);
    }
}
