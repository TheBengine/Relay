// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/commands/ThemeSettingsCommands.tsx

use super::settings_state::{theme_settings, EditorTab, FocusTarget, Placement, QUICK_CSS_EDITOR_FILE};
use shared::theme_settings::applied_css;
use std::cell::RefCell;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::state::ModalType;
use view::prelude::*;

/// How the editor takes the focus, and whether it has it.
pub struct FocusHandle {
    pub focus: Box<dyn Fn()>,
    pub has_focus: Box<dyn Fn() -> bool>,
}

/// The code editor that is there now, for buttons outside it.
pub trait OpenEditor {
    /// Puts the text in place of the selection.
    fn insert(&self, text: &str);
    /// The whole text again as it is stored.
    fn revert(&self, css: &str);
}

thread_local! {
    static FOCUS_HANDLE: RefCell<Option<Rc<FocusHandle>>> = const { RefCell::new(None) };
    static EDITOR: RefCell<Option<Rc<dyn OpenEditor>>> = const { RefCell::new(None) };
    static FOCUS_BEFORE_OPEN: RefCell<Option<HtmlElement>> = const { RefCell::new(None) };
}

pub fn set_quick_css_editor_focus_handle(handle: Option<FocusHandle>) {
    FOCUS_HANDLE.set(handle.map(Rc::new));
}
/// Until what it answers is dropped.
pub fn register_quick_css_editor(editor: Rc<dyn OpenEditor>) -> Cleanup {
    EDITOR.set(Some(editor.clone()));
    Cleanup::new(move || {
        EDITOR.with_borrow_mut(|current| {
            if current.as_ref().is_some_and(|current| Rc::ptr_eq(current, &editor)) {
                *current = None;
            }
        });
    })
}

pub fn insert_into_quick_css_editor(text: &str) {
    theme_settings().tab.set(EditorTab::Css);
    theme_settings().pending_focus.set(Some(FocusTarget::Editor));
    if let Some(editor) = EDITOR.with_borrow(Clone::clone) {
        editor.insert(text);
    }
}
pub fn revert_quick_css_editor(css: &str) {
    if let Some(editor) = EDITOR.with_borrow(Clone::clone) {
        editor.revert(css);
    }
}

pub fn flush_quick_css_writes() {
    theme_settings().flush_writes();
    super::editor_session::flush_editor_history();
}

pub fn app_focus_before_editor() -> Option<HtmlElement> {
    FOCUS_BEFORE_OPEN.with_borrow(Clone::clone).filter(|element| element.is_connected())
}
fn remember_focus() {
    let active = dom::document().active_element().and_then(|active| active.dyn_into::<HtmlElement>().ok());
    FOCUS_BEFORE_OPEN.set(active.filter(|active| active.tag_name() != "BODY"));
}
fn focus_handle() -> Option<Rc<FocusHandle>> {
    FOCUS_HANDLE.with_borrow(Clone::clone)
}

pub fn focus_quick_css_editor() {
    if untracked(|| theme_settings().placement()) == Some(Placement::Window) {
        if let Some(window) = theme_settings().window() {
            let _ = window.focus();
        }
    }
    if let Some(handle) = focus_handle() {
        (handle.focus)();
    }
}
fn return_focus_to_app() {
    let _ = dom::window().focus();
    if let Some(target) = app_focus_before_editor() {
        let _ = target.focus();
        return;
    }
    let active = dom::document().active_element().and_then(|active| active.dyn_into::<HtmlElement>().ok());
    if let Some(frame) = active.filter(|active| active.tag_name() == "IFRAME") {
        let _ = frame.blur();
    }
}

fn close_editor_with_closed_window() {
    let in_window = untracked(|| theme_settings().placement()) == Some(Placement::Window);
    let closed = theme_settings().window().is_some_and(|window| window.closed().unwrap_or(true));
    if in_window && closed {
        close_quick_css_editor(None);
    }
}

/// `None` is the quick CSS, else the id of a theme.
pub fn open_quick_css_editor(file: Option<Str>) {
    let file = file.unwrap_or_else(|| QUICK_CSS_EDITOR_FILE.into());
    modal_commands::pop_by_modal_type(ModalType::UserSettings);
    close_editor_with_closed_window();
    if untracked(|| theme_settings().is_open()) {
        theme_settings().request_file(file);
        theme_settings().tab.set(EditorTab::Css);
        theme_settings().pending_focus.set(Some(FocusTarget::Editor));
        focus_quick_css_editor();
        return;
    }
    remember_focus();
    theme_settings().open(file);
}
/// The settings turn to the themes when they are open already.
pub fn open_themes_settings() {
    if rx::untracked(|| ui::state::modal::modals().has_modal_of_modal_type(ui::state::modal::ModalType::UserSettings)) {
        state::slots::SELECT_USER_SETTINGS_TAB.call(("themes", None));
    } else {
        state::slots::OPEN_USER_SETTINGS.call(Some("themes"));
    }
}

pub fn open_quick_css_editor_tab(tab: EditorTab) {
    open_quick_css_editor(None);
    theme_settings().tab.set(tab);
    theme_settings().pending_focus.set(Some(FocusTarget::Tab));
}

/// The keyboard shortcut: opens the editor, or goes between it and the app.
pub fn toggle_quick_css_editor_focus() {
    close_editor_with_closed_window();
    if !untracked(|| theme_settings().is_open()) {
        remember_focus();
        theme_settings().open(QUICK_CSS_EDITOR_FILE.into());
    } else if focus_handle().is_some_and(|handle| (handle.has_focus)()) {
        return_focus_to_app();
    } else {
        remember_focus();
        focus_quick_css_editor();
    }
}
pub fn toggle_custom_css() {
    applied_css().toggle_custom_css();
}

pub fn move_quick_css_editor(placement: Placement) {
    flush_quick_css_writes();
    theme_settings().move_to(placement, untracked(|| theme_settings().generation()));
}
/// `None` closes the one that is there now.
pub fn close_quick_css_editor(generation: Option<u32>) {
    let now = untracked(|| theme_settings().generation());
    if generation.is_some_and(|generation| generation != now) || !untracked(|| theme_settings().is_open()) {
        return;
    }
    let had_focus = focus_handle().is_some_and(|handle| (handle.has_focus)());
    flush_quick_css_writes();
    theme_settings().close(now);
    super::editor_session::forget_opened_css();
    if had_focus {
        return_focus_to_app();
    }
    FOCUS_BEFORE_OPEN.set(None);
}
