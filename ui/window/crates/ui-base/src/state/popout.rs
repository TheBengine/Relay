// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Popout.ts and features/ui/commands/PopoutCommands.ts

use super::keyboard_mode;
use crate::popover::PopoutDefinition;
use crate::utils::in_next_frame;
use crate::utils::pointer_activation_focus::should_restore_focus_to;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{Document, FocusOptions};

rx::store!(pub fn popouts() -> Popouts = Popouts::default(););

type Definition = Rc<PopoutDefinition>;

/// Who gets the focus when it closes.
#[derive(Clone)]
struct FocusMeta {
    target: Option<HtmlElement>,
    keyboard_mode: bool,
    return_focus_ref: Option<ElementRef>,
}
impl FocusMeta {
    fn of(popout: &PopoutDefinition) -> Self {
        let given = popout.return_focus_ref.as_ref().and_then(ElementRef::get).map(JsCast::unchecked_into);
        let target = given.unwrap_or_else(|| popout.target.clone());
        let keyboard_mode = untracked(|| keyboard_mode().enabled());
        let restores = should_restore_focus_to(Some(&target), keyboard_mode);
        Self { target: restores.then_some(target), keyboard_mode, return_focus_ref: popout.return_focus_ref.clone() }
    }
}

/// The popouts that are open, in the order they were opened. `popover::Popouts` shows them.
#[derive(Default)]
pub struct Popouts {
    all: Obs<Vec<Definition>>,
    closing: Obs<Vec<Str>>,
    focus: RefCell<Vec<(Str, FocusMeta)>>,
}

fn is_in(popout: &PopoutDefinition, document: Option<&Document>) -> bool {
    document.is_none_or(|document| popout.target.owner_document().as_ref() == Some(document))
}
fn find<'a>(all: &'a [Definition], key: &str) -> Option<&'a Definition> {
    all.iter().find(|popout| popout.key == key)
}
/// Itself and what it was opened from.
fn chain(all: &[Definition], key: &Str) -> Vec<Str> {
    let (mut keys, mut next) = (Vec::new(), Some(key.clone()));
    while let Some(popout) = next.and_then(|key| find(all, &key)).filter(|popout| !keys.contains(&popout.key)) {
        keys.push(popout.key.clone());
        next = popout.depends_on.clone();
    }
    keys
}

impl Popouts {
    fn set(&self, all: Vec<Definition>, closing: impl Fn(&Str) -> bool) {
        let closing = self.closing.get_untracked().into_iter().filter(|key| find(&all, key).is_some() && closing(key));
        let closing = closing.collect::<Vec<_>>();
        batch(|| {
            self.closing.set(closing);
            self.all.set_always(all);
        });
    }

    /// Shows it; others of the same window close, except those it was opened from.
    pub fn open(&self, mut popout: PopoutDefinition) {
        let key = popout.key.clone();
        let meta = FocusMeta::of(&popout);
        popout.return_focus_on_close = meta.target.is_some();
        popout.depends_on = popout.depends_on.filter(|key| !key.is_empty());
        let mut all = self.all.get_untracked();
        let kept = popout.depends_on.as_ref().map(|parent| chain(&all, parent)).unwrap_or_default();
        let document = popout.target.owner_document();
        all.retain(|other| other.key != key && (kept.contains(&other.key) || !is_in(other, document.as_ref())));
        let on_open = popout.on_open.clone();
        all.push(Rc::new(popout));
        self.focus.borrow_mut().retain(|(known, _)| *known != key && find(&all, known).is_some());
        self.focus.borrow_mut().push((key.clone(), meta));
        self.set(all, |closing| *closing != key);
        if let Some(on_open) = on_open {
            on_open.run();
        }
    }

    /// Closes it, after its last movement if it has one.
    pub fn request_close(&self, key: &Str) {
        let all = self.all.get_untracked();
        let Some(popout) = find(&all, key) else { return };
        if !popout.animation_type.is_profile_slide() {
            self.finish_close(key);
        } else if !untracked(|| self.is_closing(key)) {
            self.closing.update(|closing| closing.push(key.clone()));
        }
    }

    /// `PopoutState.close(key)`: at once, together with everything opened from it.
    pub fn finish_close(&self, key: &Str) {
        let mut all = self.all.get_untracked();
        let closed = find(&all, key).cloned();
        let mut meta = None;
        if let Some(closed) = &closed {
            let known = self.focus.borrow().iter().find(|(known, _)| known == key).map(|(_, meta)| meta.clone());
            meta = Some(known.unwrap_or_else(|| FocusMeta::of(closed)));
            let mut gone = vec![key.clone()];
            while let Some(more) = all.iter().find(|popout| {
                popout.depends_on.as_ref().is_some_and(|parent| gone.contains(parent)) && !gone.contains(&popout.key)
            }) {
                gone.push(more.key.clone());
            }
            all.retain(|popout| !gone.contains(&popout.key));
            self.focus.borrow_mut().retain(|(known, _)| !gone.contains(known));
            self.set(all, |_| true);
        }
        if let Some(on_close) = closed.and_then(|closed| closed.on_close.clone()) {
            on_close.run();
        }
        self.focus.borrow_mut().retain(|(known, _)| known != key);
        if let Some(meta) = meta {
            give_focus_back(meta);
        }
    }

    pub fn close_all(&self) {
        self.request_close_all(None);
    }
    pub fn close_all_for_document(&self, document: &Document) {
        self.request_close_all(Some(document));
    }

    fn request_close_all(&self, document: Option<&Document>) {
        let all = self.all.get_untracked();
        let (moving, still): (Vec<_>, Vec<_>) =
            all.iter().filter(|popout| is_in(popout, document)).partition(|popout| popout.animation_type.is_profile_slide());
        if moving.is_empty() {
            if !still.is_empty() {
                self.close_all_immediately(document);
            }
            return;
        }
        self.closing.update(|closing| {
            for popout in moving {
                if !closing.contains(&popout.key) {
                    closing.push(popout.key.clone());
                }
            }
        });
        still.into_iter().for_each(|popout| self.finish_close(&popout.key));
    }

    pub fn close_all_immediately(&self, document: Option<&Document>) {
        let all = self.all.get_untracked();
        for popout in all.iter().filter(|popout| is_in(popout, document)) {
            if let Some(on_close) = &popout.on_close {
                on_close.run();
            }
        }
        let mut left = self.all.get_untracked();
        left.retain(|popout| !is_in(popout, document));
        self.focus.borrow_mut().retain(|(known, _)| find(&left, known).is_some());
        self.set(left, |_| true);
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.all.with(|all| find(all, key).is_some())
    }
    pub fn is_closing(&self, key: &str) -> bool {
        self.closing.with(|closing| closing.iter().any(|known| known == key))
    }
    pub fn should_return_focus(&self, key: &str) -> bool {
        self.focus.borrow().iter().any(|(known, meta)| known == key && meta.target.is_some())
    }
    pub fn has_dependents(&self, key: &str) -> bool {
        self.all.with(|all| all.iter().any(|popout| popout.depends_on.as_ref().is_some_and(|parent| parent == key)))
    }
    pub fn is_dependent_on(&self, key: &Str, ancestor: &str) -> bool {
        self.all.with(|all| {
            let chain = chain(all, key);
            chain.iter().filter_map(|key| find(all, key)?.depends_on.as_ref()).any(|parent| parent == ancestor)
        })
    }
    /// Those of one window, the topmost last.
    pub fn in_document(&self, document: &Document) -> Vec<Rc<PopoutDefinition>> {
        self.all.with(|all| all.iter().filter(|popout| is_in(popout, Some(document))).cloned().collect())
    }
    pub fn requires_backdrop(&self, document: &Document) -> bool {
        let all = self.in_document(document);
        all.iter().rfind(|popout| !self.is_closing(&popout.key)).is_some_and(|top| !top.disable_backdrop)
    }
}

fn give_focus_back(meta: FocusMeta) {
    if let Some(target) = meta.target.clone() {
        view::queue_microtask(move || attempt_focus(meta, target, 5, false));
    }
}

fn attempt_focus(meta: FocusMeta, initial: HtmlElement, retries: u32, waited: bool) {
    let given = meta.return_focus_ref.as_ref().and_then(ElementRef::get).filter(|given| given.is_connected());
    let target = given.map(JsCast::unchecked_into).or_else(|| initial.is_connected().then(|| initial.clone()));
    let Some(target): Option<HtmlElement> = target else {
        if retries > 0 {
            in_next_frame(move || attempt_focus(meta, initial, retries - 1, true));
        }
        return;
    };
    let document = initial.owner_document().unwrap_or_else(dom::document);
    let active = document.active_element();
    let is_lost = active.is_none_or(|active| Some(&active) == document.body().as_deref() || !active.is_connected());
    if waited && !is_lost {
        return;
    }
    if retries > 0 && target.closest("[aria-hidden=\"true\"], [data-floating-ui-inert]").ok().flatten().is_some() {
        in_next_frame(move || attempt_focus(meta, initial, retries - 1, waited));
        return;
    }
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    if target.focus_with_options(&options).is_ok() && meta.keyboard_mode {
        keyboard_mode().enter(false);
    }
}
