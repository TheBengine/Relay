// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/commands/ModalCommands.ts

//! Opens and closes windows: `modal_commands::push(|| jsx! { <CreateGuildModal/> })`.

use super::context_menu_commands;
use crate::state::modal::{modals, ModalRender, ModalType};
use std::cell::Cell;
use ui_base::overlay::portal_host::active_portal_host;
use view::prelude::*;
use view::web::Document;
use view::Component;

fn generate_modal_key() -> Str {
    thread_local! { static COUNTER: Cell<u32> = const { Cell::new(0) }; }
    COUNTER.set(COUNTER.get() + 1);
    format!("modal{}", COUNTER.get()).into()
}

fn command_owner_document() -> Document {
    rx::untracked(active_portal_host).and_then(|host| host.owner_document()).unwrap_or_else(dom::document)
}

/// Settings always open in the main window.
fn portal_host_for(is_background: bool) -> Option<HtmlElement> {
    let host = rx::untracked(active_portal_host)?;
    let elsewhere = host.owner_document() != Some(dom::document());
    (!(is_background && elsewhere)).then_some(host)
}

fn push_modal(modal: ModalRender, key: Option<Str>, portal_host: Option<HtmlElement>) {
    context_menu_commands::close();
    let duplicate = |modal_type| rx::untracked(|| modals().has_modal_of_modal_type(modal_type));
    if modal.modal_type.is_some_and(duplicate) {
        return;
    }
    let is_background = modal.modal_type.is_some();
    let host = portal_host.or_else(|| portal_host_for(is_background));
    modals().push(modal, key.unwrap_or_else(generate_modal_key), is_background, host);
}

/// With a type: `modal(|| jsx! {...}).of_type(ModalType::UserSettings)`.
pub fn modal(render: impl Fn() -> Node + 'static) -> ModalRender {
    render.into()
}

pub fn push(modal: impl Into<ModalRender>) {
    push_modal(modal.into(), None, None);
}

pub fn push_to_portal_host(modal: impl Into<ModalRender>, portal_host: HtmlElement) {
    push_modal(modal.into(), None, Some(portal_host));
}

/// A window with this key that is open already is drawn anew instead.
pub fn push_with_key(modal: impl Into<ModalRender>, key: impl Into<Str>) {
    let (modal, key) = (modal.into(), key.into());
    context_menu_commands::close();
    if rx::untracked(|| modals().has_modal(&key)) && modal.modal_type.is_none() {
        modals().update(&key, |_| modal, Some(false), None);
        return;
    }
    push_modal(modal, Some(key), None);
}

pub fn update(key: &str, updater: impl FnOnce(ModalRender) -> ModalRender) {
    modals().update(key, updater, None, None);
}

/// Closes the topmost.
pub fn pop() {
    modals().pop(&command_owner_document());
}

pub fn top_modal_key() -> Option<Str> {
    Some(modals().get_modal(&command_owner_document())?.key)
}

pub fn has_modal_open() -> bool {
    modals().has_modal_open(&command_owner_document())
}

pub fn pop_with_key(key: &str) {
    modals().pop_key(key);
}

/// `pop_by_type::<CreateGuildModal>()`
pub fn pop_by_type<C: Component>() {
    modals().pop_by_type::<C>(&command_owner_document());
}

pub fn pop_all_by_type<C: Component>() {
    let document = command_owner_document();
    while rx::untracked(|| modals().ordered(&document).iter().any(|modal| modal.entry.modal.node().is::<C>())) {
        modals().pop_by_type::<C>(&document);
    }
}

pub fn pop_by_modal_type(modal_type: ModalType) {
    modals().pop_by_modal_type(modal_type, &command_owner_document());
}

pub fn pop_all() {
    modals().pop_all();
}
