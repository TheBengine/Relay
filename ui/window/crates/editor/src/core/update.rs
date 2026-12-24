// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalUpdates.ts and LexicalUpdateTags.ts

//! Changing the field: who may, in what order, and when it is shown.

use super::editor::{Dirt, DirtyElements, Editor, KeySet, List, Transform, Updated};
use super::node::{Key, ROOT};
use super::selection::{self, RangeSel};
use super::state::State;
use super::{collect, commands, dom, dom_selection, mutations, normalize, reconciler, theme};
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use web_sys::Event;

pub mod tag {
    pub const HISTORIC: &str = "historic";
    pub const HISTORY_PUSH: &str = "history-push";
    pub const HISTORY_MERGE: &str = "history-merge";
    pub const PASTE: &str = "paste";
    pub const CUT: &str = "cut";
    pub const DEFER_COMPOSITION_MERGE: &str = "defer-composition-merge";
    pub const SKIP_SCROLL_INTO_VIEW: &str = "skip-scroll-into-view";
    pub const SKIP_DOM_SELECTION: &str = "skip-dom-selection";
    pub const SKIP_SELECTION_FOCUS: &str = "skip-selection-focus";
    pub const FOCUS: &str = "focus";
    pub const COMPOSITION_START: &str = "composition-start";
    pub const COMPOSITION_END: &str = "composition-end";
}

pub type Deferred = Box<dyn FnOnce()>;
pub(super) type Queued = (Box<dyn FnOnce()>, UpdateOptions);

#[derive(Default)]
pub struct UpdateOptions {
    pub tags: Vec<&'static str>,
    pub after: Option<Deferred>,
    pub skip_transforms: bool,
    /// Shown at once, not when the browser is done with the present event.
    pub discrete: bool,
    pub event: Option<Event>,
}
impl UpdateOptions {
    pub fn tag(tag: &'static str) -> Self {
        Self { tags: vec![tag], ..Self::default() }
    }
    pub fn discrete() -> Self {
        Self { discrete: true, ..Self::default() }
    }
}

/// What reading and writing nodes works on right now.
#[derive(Clone, Default)]
pub(super) struct Active {
    editor: Option<Editor>,
    state: Option<State>,
    read_only: bool,
}
thread_local! {
    static ACTIVE: RefCell<Active> = RefCell::default();
}

impl Active {
    fn enter(editor: Option<&Editor>, state: &State, read_only: bool) -> Active {
        ACTIVE.replace(Active { editor: editor.cloned(), state: Some(state.clone()), read_only })
    }
    fn restore(self) {
        ACTIVE.replace(self);
    }
    pub fn state() -> State {
        ACTIVE.with_borrow(|active| active.state.clone()).unwrap_or_else(|| {
            warn("The text field was read outside of an update.");
            State::empty()
        })
    }
    pub fn editor() -> Option<Editor> {
        ACTIVE.with_borrow(|active| active.editor.clone())
    }
}

pub(super) fn warn(text: &str) {
    web_sys::console::error_1(&text.into());
}
pub(super) fn is_read_only() -> bool {
    ACTIVE.with_borrow(|active| active.read_only || active.state.as_ref().is_some_and(|state| state.0.read_only.get()))
}
pub(super) fn is_writing(editor: &Editor) -> bool {
    ACTIVE.with_borrow(|active| active.editor.as_ref() == Some(editor) && !active.read_only)
}
pub(super) fn composition_key() -> Option<Key> {
    if is_read_only() {
        return None;
    }
    Active::editor()?.0.composition_key.get()
}
pub(super) fn set_composition_key(key: Option<Key>) {
    let Some(editor) = Active::editor() else { return };
    let previous = editor.0.composition_key.get();
    if key != previous {
        editor.0.composition_key.set(key);
        editor.0.composition_merge_held.set(None);
        for key in [previous, key].into_iter().flatten().filter(|key| key.exists()) {
            key.mark_dirty();
        }
    }
}
/// `$getEditor()`; there is one in every update.
pub fn editor() -> Option<Editor> {
    Active::editor()
}
pub fn selection() -> Option<RangeSel> {
    Active::state().selection()
}
pub fn previous_selection() -> Option<RangeSel> {
    Active::editor()?.state().selection()
}
pub fn set_selection(selection: Option<RangeSel>) {
    if let Some(selection) = &selection {
        selection.set_dirty(true);
    }
    Active::state().set_selection(selection);
}
pub fn has_tag(tag: &str) -> bool {
    Active::editor().is_some_and(|editor| editor.0.tags.borrow().contains(tag))
}
pub fn add_tag(tag: &'static str) {
    if let Some(editor) = Active::editor() {
        editor.0.tags.borrow_mut().insert(tag);
    }
}
/// Runs when the present update is on the page.
pub fn after_update(f: impl FnOnce() + 'static) {
    if let Some(editor) = Active::editor() {
        editor.0.deferred.borrow_mut().push(Box::new(f));
    }
}

impl State {
    pub fn read<R>(&self, editor: Option<&Editor>, f: impl FnOnce() -> R) -> R {
        let before = Active::enter(editor, self, true);
        let result = f();
        before.restore();
        result
    }
}

impl Editor {
    /// Shows what is waiting, then reads.
    pub fn read<R>(&self, f: impl FnOnce() -> R) -> R {
        if !self.0.telling.get() {
            commit(self);
        }
        self.read_latest(f)
    }
    pub fn read_latest<R>(&self, f: impl FnOnce() -> R) -> R {
        self.state().read(Some(self), f)
    }
    pub fn read_pending<R>(&self, f: impl FnOnce() -> R) -> R {
        self.pending().unwrap_or_else(|| self.state()).read(Some(self), f)
    }
    pub fn update(&self, f: impl FnOnce() + 'static) {
        self.update_with(UpdateOptions::default(), f);
    }
    pub fn update_with(&self, options: UpdateOptions, f: impl FnOnce() + 'static) {
        if self.0.updating.get() {
            self.0.updates.borrow_mut().push((Box::new(f), options));
        } else {
            let mut f = Some(f);
            begin(self, options, &mut || {
                if let Some(f) = f.take() {
                    f();
                }
            });
        }
    }
    /// Runs at once: inside the update that is going on, or in one of its own.
    pub fn update_sync(&self, f: impl FnOnce()) {
        if is_writing(self) && !is_read_only() {
            f();
        } else {
            self.update_sync_with(UpdateOptions::default(), f);
        }
    }
    pub(super) fn update_sync_with(&self, options: UpdateOptions, f: impl FnOnce()) {
        let mut f = Some(f);
        begin(self, options, &mut || {
            if let Some(f) = f.take() {
                f();
            }
        });
    }
}

fn apply_all_transforms(editor: &Editor) {
    let inner = &editor.0;
    let composing = composition_key();
    let mut cache: FxHashMap<&'static str, Vec<Transform>> = FxHashMap::default();
    let mut transform = |key: Key| {
        if Some(key) == composing || !key.is_attached() {
            return;
        }
        let kind = key.kind();
        let list = cache.entry(kind).or_insert_with(|| {
            let all = inner.transforms.borrow();
            all.get(kind).map(|all| all.iter().map(|(_, f)| f.clone()).collect()).unwrap_or_default()
        });
        if key == ROOT {
            normalize::wrap_inline_children(ROOT);
        }
        for f in list.iter() {
            f(key);
            if !key.is_attached() {
                break;
            }
        }
    };
    let mut leaves = inner.dirty_leaves.take();
    let (mut all_leaves, mut all_elements) = (KeySet::default(), DirtyElements::default());
    let mut rounds = 0;
    while !leaves.is_empty() || !inner.dirty_elements.borrow().is_empty() {
        rounds += 1;
        if rounds > 100 {
            warn("The text field's transforms never come to rest.");
            break;
        }
        for key in std::mem::take(&mut leaves) {
            if key.exists() && key.is_simple_text() && !key.is_unmergeable() && key.is_attached() {
                normalize::text(key);
            }
            if key.exists() {
                transform(key);
            }
            all_leaves.insert(key);
        }
        leaves = inner.dirty_leaves.take();
        if !leaves.is_empty() {
            continue;
        }
        let mut elements = inner.dirty_elements.take();
        if elements.shift_remove(&ROOT).is_some() {
            elements.insert(ROOT, true);
        }
        for (key, on_purpose) in elements {
            all_elements.insert(key, on_purpose);
            if on_purpose && key.exists() {
                transform(key);
            }
        }
        leaves = inner.dirty_leaves.take();
    }
    all_leaves.extend(leaves);
    all_elements.extend(inner.dirty_elements.take());
    *inner.dirty_leaves.borrow_mut() = all_leaves;
    *inner.dirty_elements.borrow_mut() = all_elements;
}

pub(super) fn commit(editor: &Editor) {
    if editor.pending().is_some() && Active::editor().as_ref() != Some(editor) {
        mutations::flush_root(editor, false, true);
    }
    let endless = tell_pending_selection(editor);
    commit_now(editor);
    if endless {
        warn("Listeners of the text field's selection change it without end.");
    }
}

fn commit_now(editor: &Editor) {
    let inner = &editor.0;
    let Some(next) = inner.pending.take() else {
        if !inner.updating.get() && !inner.deferred.borrow().is_empty() {
            let deferred = inner.deferred.take();
            run_deferred(editor, deferred);
        }
        return;
    };
    let previous = inner.state.replace(next.clone());
    let (current_selection, next_selection) = (previous.selection(), next.selection());
    let changed = inner.dirt.get() != Dirt::None;
    let was_updating = inner.updating.get();
    let root = editor.root_element();
    if let (Some(root), true, Some(observer)) = (&root, changed, inner.observer.borrow().as_ref()) {
        let before = Active::enter(Some(editor), &next, false);
        inner.updating.set(true);
        observer.disconnect();
        theme::with(inner.theme, || reconciler::reconcile_root(&previous, &next, editor));
        observer.observe(root);
        inner.updating.set(was_updating);
        before.restore();
    }
    next.0.read_only.set(true);
    let (mut dirty_leaves, mut dirty_elements, mut normalized) = Default::default();
    if changed {
        inner.dirt.set(Dirt::None);
        dirty_leaves = inner.dirty_leaves.take();
        dirty_elements = inner.dirty_elements.take();
        normalized = inner.normalized.take();
    }
    let tags = inner.tags.take();
    let deferred = if was_updating { Vec::new() } else { inner.deferred.take() };
    collect::decorators(editor, &next);
    if let (Some(root), Some(dom_selection)) = (&root, dom::selection()) {
        let selection_changed = next_selection.as_ref().is_none_or(|next| next.is_dirty());
        if editor.is_editable()
            && (changed || selection_changed || next_selection != current_selection)
            && !tags.contains(tag::SKIP_DOM_SELECTION)
        {
            let before = Active::enter(Some(editor), &next, is_reading());
            let observer = inner.observer.borrow();
            if let Some(observer) = observer.as_ref() {
                observer.disconnect();
            }
            if changed || selection_changed {
                dom_selection::show(
                    current_selection.as_ref(),
                    next_selection.as_ref(),
                    editor,
                    &dom_selection,
                    &tags,
                    root,
                );
            }
            if let Some(observer) = observer.as_ref() {
                observer.observe(root);
            }
            before.restore();
        }
    }
    let was_telling = inner.telling.replace(true);
    if let Some(decorators) = inner.pending_decorators.take() {
        *inner.decorators.borrow_mut() = decorators.clone();
        tell(editor, &inner.on_decorators, |listener| listener(&decorators));
    }
    let updated = Updated { state: next, previous, dirty_leaves, dirty_elements, normalized, tags };
    tell(editor, &inner.on_update, |listener| listener(&updated));
    inner.telling.set(was_telling);
    if !was_updating {
        run_deferred(editor, deferred);
    }
    run_queued(editor);
}

fn is_reading() -> bool {
    ACTIVE.with_borrow(|active| active.read_only)
}

pub(super) fn tell<F: ?Sized>(editor: &Editor, listeners: &List<F>, call: impl Fn(&F)) {
    let was_updating = editor.0.updating.replace(true);
    let all: Vec<_> = listeners.borrow().iter().map(|(_, listener)| listener.clone()).collect();
    for listener in all {
        call(&listener);
    }
    editor.0.updating.set(was_updating);
}

fn selection_moved(editor: &Editor, selection: &Option<RangeSel>) -> bool {
    *selection != *editor.0.last_notified.borrow()
}

/// True when listeners keep changing the selection.
fn tell_pending_selection(editor: &Editor) -> bool {
    if editor.0.notifying.replace(true) {
        return false;
    }
    let mut endless = false;
    for count in 0.. {
        let Some(pending) = editor.pending() else { break };
        let selection = pending.selection();
        if !selection_moved(editor, &selection) {
            break;
        }
        let hidden = !editor.root_element().is_some_and(|root| root.is_connected());
        if hidden || count == 100 {
            *editor.0.last_notified.borrow_mut() = selection.map(|selection| selection.copy());
            endless = !hidden;
            break;
        }
        begin_inner(editor, UpdateOptions::default(), true, &mut || {
            editor.dispatch(commands::SELECTION_CHANGE, ());
        });
    }
    editor.0.notifying.set(false);
    endless
}

pub(super) fn dispatch_selection_change(editor: &Editor, selection: &Option<RangeSel>, force: bool) {
    if force || selection_moved(editor, selection) {
        editor.dispatch(commands::SELECTION_CHANGE, ());
    }
}

fn run_queued(editor: &Editor) {
    let inner = &editor.0;
    if inner.updates.borrow().is_empty() {
        inner.cascade.set(0);
        return;
    }
    if inner.cascade.replace(inner.cascade.get() + 1) > 99 {
        inner.updates.borrow_mut().clear();
        inner.cascade.set(0);
        warn("Listeners of the text field ask for new updates without end.");
        return;
    }
    let (f, options) = inner.updates.borrow_mut().remove(0);
    let mut f = Some(f);
    begin(editor, options, &mut || {
        if let Some(f) = f.take() {
            f();
        }
    });
}

fn run_deferred(editor: &Editor, deferred: Vec<Deferred>) {
    if deferred.is_empty() {
        return;
    }
    let was_updating = editor.0.updating.replace(true);
    for f in deferred {
        f();
    }
    editor.0.updating.set(was_updating);
}

/// Runs what was asked for during the update, as part of it.
fn run_nested(editor: &Editor, mut skip_transforms: bool) -> bool {
    loop {
        let next = {
            let mut updates = editor.0.updates.borrow_mut();
            if updates.is_empty() {
                return skip_transforms;
            }
            updates.remove(0)
        };
        let (f, options) = next;
        skip_transforms |= options.skip_transforms;
        // An update before this one may have begun a state of its own, when the field was read in between.
        let is_open = |pending: &State| ACTIVE.with_borrow(|active| active.state.as_ref() == Some(pending));
        match editor.pending().filter(is_open) {
            Some(pending) => {
                if options.discrete {
                    pending.0.flush_sync.set(true);
                }
                editor.0.deferred.borrow_mut().extend(options.after);
                editor.0.tags.borrow_mut().extend(options.tags);
                f();
            }
            None => {
                let mut f = Some(f);
                begin(editor, options, &mut || {
                    if let Some(f) = f.take() {
                        f();
                    }
                });
            }
        }
    }
}

pub(super) fn begin(editor: &Editor, options: UpdateOptions, f: &mut dyn FnMut()) {
    begin_inner(editor, options, false, f);
}

fn begin_inner(editor: &Editor, options: UpdateOptions, skip_commit: bool, f: &mut dyn FnMut()) {
    let inner = &editor.0;
    inner.tags.borrow_mut().extend(options.tags);
    inner.deferred.borrow_mut().extend(options.after);
    let current = editor.state();
    let (pending, cloned) = match editor.pending() {
        Some(pending) if !pending.0.read_only.get() => (pending, false),
        other => {
            let pending = other.unwrap_or_else(|| current.clone()).branch();
            *inner.pending.borrow_mut() = Some(pending.clone());
            (pending, true)
        }
    };
    pending.0.flush_sync.set(options.discrete);
    let last_notified = inner.last_notified.borrow().clone();
    let before = Active::enter(Some(editor), &pending, false);
    let was_updating = inner.updating.replace(true);
    if cloned {
        pending.set_selection(match editor.root_element() {
            None => current.selection().map(|selection| selection.copy()),
            Some(_) => selection::from_page(editor, options.event.as_ref()),
        });
    }
    let composing = inner.composition_key.get();
    f();
    let skip_transforms = run_nested(editor, options.skip_transforms);
    if skip_transforms {
        pending.0.skips_transforms.set(true);
    }
    // Shown already when `f` read the field in between; later changes stand in a state of their own.
    let is_shown = pending.0.read_only.get();
    if let Some(selection) = pending.selection().filter(|_| !is_shown) {
        selection.clamp();
    }
    if inner.dirt.get() != Dirt::None && !is_shown {
        if skip_transforms {
            normalize::all_dirty(editor);
        } else {
            apply_all_transforms(editor);
        }
        run_nested(editor, false);
        collect::nodes(editor, &current, &pending);
    }
    if composing != inner.composition_key.get() {
        pending.0.flush_sync.set(true);
    }
    if let Some(selection) = pending.selection().filter(|_| !is_shown) {
        if !pending.has(selection.anchor.key()) || !pending.has(selection.focus.key()) {
            warn("The text field lost its selection, because what was selected was taken out.");
            pending.set_selection(None);
        } else {
            selection.clamp();
        }
    }
    before.restore();
    inner.updating.set(was_updating);
    if skip_commit {
        return;
    }
    let selection = pending.selection();
    let dirty_selection = selection.as_ref().is_some_and(|selection| selection.is_dirty())
        || selection != editor.state().selection();
    if inner.dirt.get() != Dirt::None || !inner.deferred.borrow().is_empty() || dirty_selection {
        if pending.0.flush_sync.replace(false) {
            commit(editor);
        } else if cloned {
            let editor = editor.downgrade();
            view::queue_microtask(move || {
                if let Some(editor) = editor.upgrade() {
                    commit(&editor);
                }
            });
        }
    } else {
        pending.0.flush_sync.set(false);
        if cloned {
            inner.tags.borrow_mut().clear();
            inner.deferred.borrow_mut().clear();
            *inner.pending.borrow_mut() = None;
            *inner.last_notified.borrow_mut() = last_notified;
        }
    }
}
