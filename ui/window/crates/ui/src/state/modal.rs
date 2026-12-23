// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Modal.ts and ModalRender.ts

//! The open windows, the topmost last. `commands::modal_commands` opens and closes them.

use crate::state::keyboard_mode;
use crate::state::toast::{toasts, ToastProps, ToastType};
use base::tr;
use std::cell::Cell;
use std::rc::Rc;
use ui_base::utils::pointer_activation_focus::should_restore_focus_to;
use view::prelude::*;
use view::web::{Document, FocusOptions};
use view::Component;

const MAX_INERT_FOCUS_RETRY_FRAMES: u32 = 120;
const FOCUS_RETURN_LIST_ITEM_SELECTOR: &str = "[role=\"article\"][id]";

rx::store!(pub fn modals() -> Modals = Modals::default(););

/// The windows with settings lie behind others that open over them, and open only once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModalType {
    UserSettings,
    GuildSettings,
    ChannelSettings,
}

/// Draws a window: `(|| jsx! { <CreateGuildModal/> }).into()`, or with a type: `modal(..).of_type(..)`.
#[derive(Clone)]
pub struct ModalRender {
    render: Rc<dyn Fn() -> Node>,
    pub modal_type: Option<ModalType>,
}
impl ModalRender {
    pub fn of_type(mut self, modal_type: ModalType) -> Self {
        self.modal_type = Some(modal_type);
        self
    }
    pub fn node(&self) -> Node {
        (self.render)()
    }
}
impl<F: Fn() -> Node + 'static> From<F> for ModalRender {
    fn from(render: F) -> Self {
        Self { render: Rc::new(render), modal_type: None }
    }
}
impl PartialEq for ModalRender {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.render, &other.render)
    }
}

#[derive(Clone, PartialEq)]
pub struct ModalEntry {
    pub modal: ModalRender,
    pub modal_type: Option<ModalType>,
    pub key: Str,
    focus_return_target: Option<HtmlElement>,
    focus_return_fallback_ids: Rc<[String]>,
    keyboard_mode_enabled: bool,
    pub restore_focus_on_close: bool,
    pub is_background: bool,
    pub owner_document: Document,
    pub portal_host: Option<HtmlElement>,
}

#[derive(Clone, PartialEq)]
pub struct StackedModal {
    pub entry: ModalEntry,
    pub stack_index: usize,
    pub is_visible: bool,
    pub needs_backdrop: bool,
    pub is_topmost: bool,
}

#[derive(Default)]
pub struct Modals {
    /// How often the windows were drawn.
    pub(crate) drawn: Cell<u32>,
    modals: Obs<Vec<ModalEntry>>,
}

/// The element itself, then what stands beside it when it is a row of a list that may be gone by then.
fn focus_return_fallback_ids(target: &HtmlElement) -> Rc<[String]> {
    let id = target.id();
    if id.is_empty() {
        return Rc::default();
    }
    let is_item = target.matches(FOCUS_RETURN_LIST_ITEM_SELECTOR).unwrap_or(false);
    let list = is_item.then(|| target.closest("[role=\"list\"]").ok().flatten()).flatten();
    let Some(items) = list.and_then(|list| list.query_selector_all(FOCUS_RETURN_LIST_ITEM_SELECTOR).ok()) else {
        return Rc::new([id]);
    };
    let id_at = |at: u32| items.item(at).map(|item| item.unchecked_into::<web::Element>().id()).filter(|id| !id.is_empty());
    let node: &web::Node = target;
    let place = (0..items.length()).find(|at| items.item(*at).as_ref() == Some(node));
    let after = place.and_then(|at| id_at(at + 1));
    let before = place.and_then(|at| at.checked_sub(1)).and_then(id_at);
    [Some(id), after, before].into_iter().flatten().collect()
}

fn owner_document_of(portal_host: Option<&HtmlElement>) -> Document {
    portal_host.and_then(|host| host.owner_document()).unwrap_or_else(dom::document)
}

impl Modals {
    /// `portal_host`: `None` is the window itself.
    pub fn push(&self, modal: ModalRender, key: Str, is_background: bool, portal_host: Option<HtmlElement>) {
        let keyboard_mode_enabled = rx::untracked(|| keyboard_mode().enabled());
        let owner_document = owner_document_of(portal_host.as_ref());
        let active: Option<HtmlElement> = owner_document.active_element().map(JsCast::unchecked_into);
        let restore_focus_on_close = should_restore_focus_to(active.as_ref(), keyboard_mode_enabled);
        let focus_return_target = active.filter(|_| restore_focus_on_close);
        let entry = ModalEntry {
            modal_type: modal.modal_type,
            modal,
            key,
            focus_return_fallback_ids: focus_return_target.as_ref().map(focus_return_fallback_ids).unwrap_or_default(),
            focus_return_target,
            keyboard_mode_enabled,
            restore_focus_on_close,
            is_background,
            owner_document,
            portal_host,
        };
        self.modals.update(|modals| modals.push(entry));
        self.check_alternating_stack_pattern();
    }

    /// Two windows that open each other over and over.
    fn check_alternating_stack_pattern(&self) {
        thread_local! { static HAS_SHOWN: Cell<bool> = const { Cell::new(false) }; }
        let last: Vec<Node> = rx::untracked(|| {
            self.modals.with(|modals| modals.iter().rev().take(5).map(|entry| entry.modal.node()).collect())
        });
        let [a, b, c, d, e] = &last[..] else { return };
        if !HAS_SHOWN.get() && !a.is_like(b) && c.is_like(a) && d.is_like(b) && e.is_like(a) {
            HAS_SHOWN.set(true);
            toasts().create_toast(ToastProps::new(ToastType::Info, tr!("Having fun?")).timeout(3000));
        }
    }

    /// Draws the window with this key anew; `portal_host` moves it as well.
    pub fn update(
        &self,
        key: &str,
        updater: impl FnOnce(ModalRender) -> ModalRender,
        is_background: Option<bool>,
        portal_host: Option<Option<HtmlElement>>,
    ) {
        self.modals.update(|modals| {
            let Some(entry) = modals.iter_mut().find(|entry| entry.key == *key) else { return };
            entry.modal = updater(entry.modal.clone());
            entry.modal_type = entry.modal.modal_type.or(entry.modal_type);
            entry.is_background = is_background.unwrap_or(entry.is_background);
            if let Some(portal_host) = portal_host {
                entry.owner_document = owner_document_of(portal_host.as_ref());
                entry.portal_host = portal_host;
            }
        });
    }

    /// The host goes away; its windows move into the page.
    pub fn release_portal_host(&self, host: &HtmlElement) {
        if !self.any(|entry| entry.portal_host.as_ref() == Some(host)) {
            return;
        }
        self.modals.update(|modals| {
            for entry in modals.iter_mut().filter(|entry| entry.portal_host.as_ref() == Some(host)) {
                entry.portal_host = None;
                entry.owner_document = dom::document();
            }
        });
    }

    fn remove_last(&self, which: impl Fn(&ModalEntry) -> bool) {
        let Some(at) = self.modals.with(|modals| modals.iter().rposition(which)) else { return };
        // The focus returns before the page is drawn without the window, so that the one below leaves it there.
        if let Some(topmost) = self.modals.with(|modals| modals.last().filter(|_| at + 1 == modals.len()).cloned()) {
            schedule_focus(topmost);
        }
        self.modals.update(|modals| modals.remove(at));
    }
    pub fn pop_key(&self, key: &str) {
        self.remove_last(|entry| entry.key == *key);
    }
    pub fn pop(&self, document: &Document) {
        self.remove_last(|entry| entry.owner_document == *document);
    }
    pub fn pop_all(&self) {
        if let Some(last) = self.modals.with(|modals| modals.last().cloned()) {
            schedule_focus(last);
            self.modals.set(Vec::new());
        }
    }
    pub fn pop_by_type<C: Component>(&self, document: &Document) {
        self.remove_last(|entry| entry.owner_document == *document && entry.modal.node().is::<C>());
    }
    pub fn pop_by_modal_type(&self, modal_type: ModalType, document: &Document) {
        self.remove_last(|entry| entry.owner_document == *document && entry.modal_type == Some(modal_type));
    }

    pub fn ordered(&self, document: &Document) -> Vec<StackedModal> {
        let modals: Vec<ModalEntry> =
            self.modals.with(|modals| modals.iter().filter(|entry| entry.owner_document == *document).cloned().collect());
        let topmost_regular = modals.iter().rposition(|entry| !entry.is_background);
        let count = modals.len();
        let stacked = modals.into_iter().enumerate().map(|(stack_index, entry)| {
            let is_visible = entry.is_background || Some(stack_index) == topmost_regular;
            StackedModal { entry, stack_index, is_visible, needs_backdrop: is_visible, is_topmost: stack_index + 1 == count }
        });
        stacked.collect()
    }

    pub fn key_at_stack_index(&self, stack_index: usize, document: &Document) -> Option<Str> {
        self.modals.with(|modals| {
            modals.iter().filter(|entry| entry.owner_document == *document).nth(stack_index).map(|entry| entry.key.clone())
        })
    }

    /// The topmost.
    pub fn get_modal(&self, document: &Document) -> Option<ModalEntry> {
        self.modals.with(|modals| modals.iter().rfind(|entry| entry.owner_document == *document).cloned())
    }

    fn any(&self, which: impl Fn(&ModalEntry) -> bool) -> bool {
        self.modals.with(|modals| modals.iter().any(which))
    }
    pub fn has_modal_open(&self, document: &Document) -> bool {
        self.any(|entry| entry.owner_document == *document)
    }
    pub fn has_modal(&self, key: &str) -> bool {
        self.any(|entry| entry.key == *key)
    }
    pub fn has_modal_of_modal_type(&self, modal_type: ModalType) -> bool {
        self.any(|entry| entry.modal_type == Some(modal_type))
    }
    pub fn has_modal_of_type<C: Component>(&self) -> bool {
        self.any(|entry| entry.modal.node().is::<C>())
    }
}

fn schedule_focus(closed: ModalEntry) {
    if let Some(target) = closed.focus_return_target {
        let ids = closed.focus_return_fallback_ids;
        let before = modals().drawn.get();
        view::queue_microtask(move || {
            let restore = move || restore_focus(target, ids, closed.keyboard_mode_enabled, 0);
            // As in React: once the windows are drawn, the one below looks where the focus is before it returns.
            if modals().drawn.get() == before {
                restore();
            } else {
                view::queue_microtask(restore);
            }
        });
    }
}

fn restore_focus(wanted: HtmlElement, ids: Rc<[String]>, keyboard_mode_enabled: bool, frame: u32) {
    let Some(document) = wanted.owner_document() else { return };
    let fallback = || ids.iter().find_map(|id| document.get_element_by_id(id)).map(JsCast::unchecked_into);
    let found = if wanted.is_connected() { Some(wanted.clone()) } else { fallback() };
    let Some(target) = found else { return };
    if matches!(target.closest("[inert]"), Ok(Some(_))) {
        if frame < MAX_INERT_FOCUS_RETRY_FRAMES {
            let next = Frame::next(move |_| restore_focus(wanted, ids, keyboard_mode_enabled, frame + 1));
            std::mem::forget(next);
        }
        return;
    }
    let active = document.active_element();
    let moved = active.is_some_and(|active| {
        Some(&active) != document.body().map(web::Element::from).as_ref() && active != *target.unchecked_ref::<web::Element>()
    });
    if frame > 0 && moved {
        return;
    }
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    if target.focus_with_options(&options).is_ok() && keyboard_mode_enabled {
        keyboard_mode().enter(false);
    }
}
