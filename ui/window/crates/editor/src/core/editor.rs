// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalEditor.ts

use super::commands::{Listeners, Off};
use super::events::InputState;
use super::node::{Class, Key, ROOT};
use super::selection::RangeSel;
use super::state::State;
use super::theme::Theme;
use super::update::{self, tag, Deferred, Queued, UpdateOptions};
use super::{dom, events, mutations};
use indexmap::{IndexMap, IndexSet};
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use web_sys::HtmlElement;

pub type KeySet = IndexSet<Key, FxBuildHasher>;
/// Elements that need a look; true when the element itself changed, not only something in it.
pub type DirtyElements = IndexMap<Key, bool, FxBuildHasher>;
pub type Decorators = IndexMap<Key, Rc<dyn Class>, FxBuildHasher>;
pub type Tags = IndexSet<&'static str, FxBuildHasher>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dirt {
    None,
    Some,
    /// Everything is drawn again.
    Full,
}

/// What an update listener is told.
pub struct Updated {
    pub state: State,
    pub previous: State,
    pub dirty_leaves: KeySet,
    pub dirty_elements: DirtyElements,
    pub normalized: KeySet,
    pub tags: Tags,
}

pub(super) type List<F> = RefCell<Vec<(u32, Rc<F>)>>;
type RootListener = dyn Fn(Option<&HtmlElement>, Option<&HtmlElement>) -> Option<Off>;
pub(super) type Transform = Rc<dyn Fn(Key)>;

#[derive(Clone)]
pub struct Editor(pub(super) Rc<Inner>);
#[derive(Clone)]
pub struct WeakEditor(Weak<Inner>);

pub struct Inner {
    pub(super) id: u32,
    pub(super) theme: Theme,
    pub(super) root: RefCell<Option<HtmlElement>>,
    pub(super) state: RefCell<State>,
    pub(super) pending: RefCell<Option<State>>,
    pub(super) composition_key: Cell<Option<Key>>,
    pub(super) composition_merge_held: Cell<Option<Key>>,
    pub(super) deferred: RefCell<Vec<Deferred>>,
    pub(super) dom: RefCell<FxHashMap<Key, HtmlElement>>,
    pub(super) updates: RefCell<Vec<Queued>>,
    pub(super) updating: Cell<bool>,
    pub(super) cascade: Cell<u32>,
    pub(super) commands: RefCell<FxHashMap<&'static str, Listeners>>,
    pub(super) transforms: RefCell<FxHashMap<&'static str, Vec<(u32, Transform)>>>,
    pub(super) on_update: List<dyn Fn(&Updated)>,
    pub(super) on_decorators: List<dyn Fn(&Decorators)>,
    pub(super) on_editable: List<dyn Fn(bool)>,
    pub(super) on_root: RefCell<Vec<(u32, Rc<RootListener>, Option<Off>)>>,
    pub(super) decorators: RefCell<Decorators>,
    pub(super) pending_decorators: RefCell<Option<Decorators>>,
    pub(super) dirt: Cell<Dirt>,
    pub(super) dirty_leaves: RefCell<KeySet>,
    pub(super) dirty_elements: RefCell<DirtyElements>,
    pub(super) normalized: RefCell<KeySet>,
    pub(super) tags: RefCell<Tags>,
    pub(super) observer: RefCell<Option<mutations::Observer>>,
    pub(super) editable: Cell<bool>,
    pub(super) input: InputState,
    pub(super) last_notified: RefCell<Option<RangeSel>>,
    pub(super) notifying: Cell<bool>,
    pub(super) telling: Cell<bool>,
    pub(super) events: RefCell<Option<events::Attached>>,
}

impl PartialEq for Editor {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl WeakEditor {
    pub fn upgrade(&self) -> Option<Editor> {
        self.0.upgrade().map(Editor)
    }
}

thread_local! {
    static IDS: Cell<u32> = const { Cell::new(0) };
}

impl Editor {
    pub fn new(theme: Theme, editable: bool) -> Self {
        Self(Rc::new(Inner {
            id: next_id(),
            theme,
            root: RefCell::default(),
            state: RefCell::new(State::empty()),
            pending: RefCell::default(),
            composition_key: Cell::default(),
            composition_merge_held: Cell::default(),
            deferred: RefCell::default(),
            dom: RefCell::default(),
            updates: RefCell::default(),
            updating: Cell::default(),
            cascade: Cell::default(),
            commands: RefCell::default(),
            transforms: RefCell::default(),
            on_update: RefCell::default(),
            on_decorators: RefCell::default(),
            on_editable: RefCell::default(),
            on_root: RefCell::default(),
            decorators: RefCell::default(),
            pending_decorators: RefCell::default(),
            dirt: Cell::new(Dirt::None),
            dirty_leaves: RefCell::default(),
            dirty_elements: RefCell::default(),
            normalized: RefCell::default(),
            tags: RefCell::default(),
            observer: RefCell::default(),
            editable: Cell::new(editable),
            input: InputState::default(),
            last_notified: RefCell::default(),
            notifying: Cell::default(),
            telling: Cell::default(),
            events: RefCell::default(),
        }))
    }
    pub fn downgrade(&self) -> WeakEditor {
        WeakEditor(Rc::downgrade(&self.0))
    }
    pub fn id(&self) -> u32 {
        self.0.id
    }
    pub(super) fn next_id(&self) -> u32 {
        next_id()
    }
    pub fn is_composing(&self) -> bool {
        self.0.composition_key.get().is_some()
    }
    pub fn root_element(&self) -> Option<HtmlElement> {
        self.0.root.borrow().clone()
    }
    pub fn element_of(&self, key: Key) -> Option<HtmlElement> {
        self.0.dom.borrow().get(&key).cloned()
    }
    /// The last state that was shown.
    pub fn state(&self) -> State {
        self.0.state.borrow().clone()
    }
    pub(super) fn pending(&self) -> Option<State> {
        self.0.pending.borrow().clone()
    }
    pub fn decorators(&self) -> Decorators {
        self.0.decorators.borrow().clone()
    }

    pub fn on_update(&self, listener: impl Fn(&Updated) + 'static) -> Off {
        let id = next_id();
        self.0.on_update.borrow_mut().push((id, Rc::new(listener)));
        self.off(move |editor| editor.0.on_update.borrow_mut().retain(|entry| entry.0 != id))
    }
    pub fn on_decorators(&self, listener: impl Fn(&Decorators) + 'static) -> Off {
        let id = next_id();
        self.0.on_decorators.borrow_mut().push((id, Rc::new(listener)));
        self.off(move |editor| editor.0.on_decorators.borrow_mut().retain(|entry| entry.0 != id))
    }
    pub fn on_editable(&self, listener: impl Fn(bool) + 'static) -> Off {
        let id = next_id();
        self.0.on_editable.borrow_mut().push((id, Rc::new(listener)));
        self.off(move |editor| editor.0.on_editable.borrow_mut().retain(|entry| entry.0 != id))
    }
    /// Called now and whenever the field gets another element: (now, before). What it returns is undone first.
    pub fn on_root(
        &self,
        listener: impl Fn(Option<&HtmlElement>, Option<&HtmlElement>) -> Option<Off> + 'static,
    ) -> Off {
        let id = next_id();
        let listener: Rc<RootListener> = Rc::new(listener);
        let undo = listener(self.root_element().as_ref(), None);
        self.0.on_root.borrow_mut().push((id, listener, undo));
        self.off(move |editor| {
            let mut all = editor.0.on_root.borrow_mut();
            let entry = all.iter().position(|entry| entry.0 == id).map(|at| all.remove(at));
            drop(all);
            if let Some((_, listener, undo)) = entry {
                if let Some(undo) = undo {
                    undo();
                }
                if let Some(undo) = listener(None, editor.root_element().as_ref()) {
                    undo();
                }
            }
        })
    }
    fn off(&self, f: impl FnOnce(Editor) + 'static) -> Off {
        let editor = self.downgrade();
        Box::new(move || {
            if let Some(editor) = editor.upgrade() {
                f(editor);
            }
        })
    }

    /// Runs on every changed node of a kind before it is shown, until nothing changes.
    pub fn on_transform(&self, kind: &'static str, transform: impl Fn(Key) + 'static) -> Off {
        let id = next_id();
        self.0.transforms.borrow_mut().entry(kind).or_default().push((id, Rc::new(transform)));
        let keys = self.state().of_kind(kind);
        if !keys.is_empty() {
            let mut options = UpdateOptions::default();
            if self.pending().is_none() {
                options.tags.push(tag::HISTORY_MERGE);
            }
            self.update_with(options, move || {
                for key in keys {
                    if key.exists() {
                        key.mark_dirty();
                    }
                }
            });
        }
        self.off(move |editor| {
            if let Some(list) = editor.0.transforms.borrow_mut().get_mut(kind) {
                list.retain(|entry| entry.0 != id);
            }
        })
    }

    pub fn set_root_element(&self, next: Option<&HtmlElement>) {
        let previous = self.root_element();
        if previous.as_ref() == next {
            return;
        }
        let pending = self.pending().unwrap_or_else(|| self.state());
        *self.0.root.borrow_mut() = next.cloned();
        if let Some(previous) = &previous {
            // Before the element is emptied, or the browser's own events would reach half a field.
            drop(self.0.events.take());
            dom::set_editor(previous, 0);
        }
        self.reset(previous.as_ref(), next, pending);
        if let Some(next) = next {
            let style = next.style();
            for (name, value) in [("user-select", "text"), ("white-space", "pre-wrap"), ("word-break", "break-word")] {
                let _ = style.set_property(name, value);
            }
            let _ = next.set_attribute("data-lexical-editor", "true");
            self.0.dirt.set(Dirt::Full);
            mutations::observe(self);
            self.0.tags.borrow_mut().insert(tag::HISTORY_MERGE);
            update::commit(self);
            *self.0.events.borrow_mut() = Some(events::attach(self, next));
        } else {
            self.0.tags.borrow_mut().insert(tag::HISTORY_MERGE);
            update::commit(self);
        }
        let was_updating = self.0.updating.replace(false);
        let ids: Vec<u32> = self.0.on_root.borrow().iter().map(|entry| entry.0).collect();
        for id in ids {
            let (listener, undo) = match self.0.on_root.borrow_mut().iter_mut().find(|entry| entry.0 == id) {
                Some(entry) => (entry.1.clone(), entry.2.take()),
                None => continue,
            };
            if let Some(undo) = undo {
                undo();
            }
            let undo = listener(next, previous.as_ref());
            if let Some(entry) = self.0.on_root.borrow_mut().iter_mut().find(|entry| entry.0 == id) {
                entry.2 = undo;
            }
        }
        self.0.updating.set(was_updating);
    }

    fn reset(&self, previous: Option<&HtmlElement>, next: Option<&HtmlElement>, pending: State) {
        let inner = &self.0;
        inner.dom.borrow_mut().clear();
        *inner.state.borrow_mut() = State::empty();
        *inner.pending.borrow_mut() = Some(pending);
        inner.composition_key.set(None);
        inner.dirt.set(Dirt::None);
        inner.dirty_leaves.borrow_mut().clear();
        inner.dirty_elements.borrow_mut().clear();
        inner.normalized.borrow_mut().clear();
        inner.input.reset();
        if let Some(observer) = inner.observer.take() {
            observer.disconnect();
        }
        if let Some(previous) = previous {
            previous.set_text_content(Some(""));
            dom::clear_key(previous);
        }
        if let Some(next) = next {
            next.set_text_content(Some(""));
            inner.dom.borrow_mut().insert(ROOT, next.clone());
            dom::set_key(next, inner.id, ROOT.0);
        }
    }

    pub fn set_state(&self, state: &State, tag: Option<&'static str>) {
        let next = if state.0.read_only.get() { state.branch_with_selection() } else { state.clone() };
        let was_empty = state.is_empty();
        mutations::flush_root(self, false, false);
        if self.pending().is_some_and(|pending| !pending.is_empty()) {
            self.0.tags.borrow_mut().extend(tag);
            update::commit(self);
        }
        *self.0.pending.borrow_mut() = Some(next);
        self.0.dirt.set(Dirt::Full);
        self.0.dirty_elements.borrow_mut().insert(ROOT, false);
        self.0.composition_key.set(None);
        let options = UpdateOptions { discrete: !self.0.updating.get(), ..UpdateOptions::default() };
        update::begin(self, options, &mut || {
            self.0.tags.borrow_mut().extend(tag);
            if was_empty {
                ROOT.append(&[Key::paragraph()]);
            }
        });
    }

    pub fn focus(&self, done: Option<Deferred>, at_start: bool) {
        let Some(root) = self.root_element() else { return };
        let _ = root.set_attribute("autocapitalize", "off");
        let mut done = done;
        self.update_sync(|| {
            match update::selection() {
                Some(selection) if !selection.is_dirty() => update::set_selection(Some(selection.copy())),
                Some(_) => {}
                None if ROOT.size() == 0 => {}
                None if at_start => {
                    ROOT.select_start();
                }
                None => {
                    ROOT.select_end();
                }
            }
            update::add_tag(tag::FOCUS);
            let (root, done) = (root.clone(), done.take());
            update::after_update(move || {
                let _ = root.remove_attribute("autocapitalize");
                if let Some(done) = done {
                    done();
                }
            });
        });
        if self.0.pending.borrow().is_none() {
            let _ = root.remove_attribute("autocapitalize");
        }
    }

    pub fn blur(&self) {
        if let Some(root) = self.root_element() {
            let _ = root.blur();
        }
        if let Ok(Some(selection)) = view::dom::window().get_selection() {
            let _ = selection.remove_all_ranges();
        }
    }

    pub fn is_editable(&self) -> bool {
        self.0.editable.get()
    }
    pub fn set_editable(&self, editable: bool) {
        if self.0.editable.replace(editable) != editable {
            update::tell(self, &self.0.on_editable, |listener| listener(editable));
        }
    }
}

fn next_id() -> u32 {
    IDS.with(|ids| {
        ids.set(ids.get() + 1);
        ids.get()
    })
}
