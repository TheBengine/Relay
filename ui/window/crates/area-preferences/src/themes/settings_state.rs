// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/state/ThemeSettingsState.ts

//! What is open and searched for on the Themes page and in the quick CSS editor. What the whole
//! window needs is in `shared::theme_settings`; trusted sites are the desktop program's.

use host::storage::{app, keys};
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::Window;

const EXPANDED_GROUPS_STORAGE_KEY: &str = "ThemeStudio:expandedGroups";
/// The "file" that is the quick CSS; the others are ids of themes.
pub const QUICK_CSS_EDITOR_FILE: &str = "quick-css";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    Panel,
    Window,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditorTab {
    Css,
    Colors,
    Themes,
    Assets,
    Reference,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocusTarget {
    Editor,
    Tab,
    Float,
    DockLeft,
    DockRight,
}

rx::store! {
    pub fn theme_settings() -> ThemeSettingsState = ThemeSettingsState {
        library_search: Obs::default(),
        token_search: Obs::default(),
        expanded_groups: Obs::new(read_expanded_groups()),
        placement: Obs::new(None),
        preferred_placement: Obs::new(read_placement()),
        tab: Obs::new(EditorTab::Css),
        pending_focus: Obs::new(None),
        generation: Obs::new(0),
        file: Obs::new(QUICK_CSS_EDITOR_FILE.into()),
        dirty: Obs::new(false),
        window: RefCell::default(),
        file_request_handler: RefCell::default(),
        write_flusher: RefCell::default(),
    };
}

pub struct ThemeSettingsState {
    pub library_search: Obs<Str>,
    pub token_search: Obs<Str>,
    expanded_groups: Obs<Vec<Str>>,
    placement: Obs<Option<Placement>>,
    preferred_placement: Obs<Placement>,
    pub tab: Obs<EditorTab>,
    pub pending_focus: Obs<Option<FocusTarget>>,
    generation: Obs<u32>,
    file: Obs<Str>,
    /// The theme that is open has changes that are not saved.
    pub dirty: Obs<bool>,
    window: RefCell<Option<Window>>,
    file_request_handler: RefCell<Option<Callback<Str>>>,
    write_flusher: RefCell<Option<Rc<dyn Fn()>>>,
}

fn read_placement() -> Placement {
    let window = app().get(keys::QUICK_CSS_EDITOR_PLACEMENT).as_deref() == Some("window");
    if window { Placement::Window } else { Placement::Panel }
}
fn read_expanded_groups() -> Vec<Str> {
    let stored = app().get(EXPANDED_GROUPS_STORAGE_KEY);
    let groups: Option<Vec<String>> = stored.and_then(|stored| serde_json::from_str(&stored).ok());
    groups.unwrap_or_default().into_iter().map(Str::from).collect()
}

impl ThemeSettingsState {
    pub fn is_group_expanded(&self, id: &str) -> bool {
        self.expanded_groups.with(|groups| groups.iter().any(|group| **group == *id))
    }
    pub fn set_group_expanded(&self, id: &'static str, expanded: bool) {
        let mut groups = self.expanded_groups.get_untracked();
        groups.retain(|group| **group != *id);
        if expanded {
            groups.push(id.into());
        }
        let names: Vec<&str> = groups.iter().map(|group| &**group).collect();
        app().set(EXPANDED_GROUPS_STORAGE_KEY, serde_json::json!(names).to_string());
        self.expanded_groups.set(groups);
    }

    pub fn placement(&self) -> Option<Placement> {
        self.placement.get()
    }
    pub fn is_open(&self) -> bool {
        self.placement.get().is_some()
    }
    /// Another number each time the editor opens, moves or closes.
    pub fn generation(&self) -> u32 {
        self.generation.get()
    }
    pub fn file(&self) -> Str {
        self.file.get()
    }

    pub fn open(&self, file: Str) {
        if untracked(|| self.is_open()) {
            return self.request_file(file);
        }
        rx::batch(|| {
            self.file.set(file);
            self.dirty.set(false);
            self.tab.set(EditorTab::Css);
            self.generation.update(|generation| *generation += 1);
            self.placement.set(Some(self.preferred_placement.get_untracked()));
            self.pending_focus.set(Some(FocusTarget::Editor));
        });
    }
    /// Does nothing when the editor has moved or closed since `generation`.
    pub fn move_to(&self, placement: Placement, generation: u32) {
        let now = self.placement.get_untracked();
        if generation != self.generation.get_untracked() || now.is_none() || now == Some(placement) {
            return;
        }
        self.window.take();
        rx::batch(|| {
            self.generation.set(generation + 1);
            self.placement.set(Some(placement));
            self.preferred_placement.set(placement);
            self.pending_focus.set(Some(FocusTarget::Editor));
        });
        app().set(keys::QUICK_CSS_EDITOR_PLACEMENT, if placement == Placement::Window { "window" } else { "panel" });
    }
    pub fn close(&self, generation: u32) {
        if generation != self.generation.get_untracked() || self.placement.get_untracked().is_none() {
            return;
        }
        self.window.take();
        rx::batch(|| {
            self.generation.set(generation + 1);
            self.placement.set(None);
            self.file.set(QUICK_CSS_EDITOR_FILE.into());
            self.dirty.set(false);
            self.pending_focus.set(None);
        });
    }

    /// The editor asks first when the open theme has changes that are not saved.
    pub fn request_file(&self, file: Str) {
        if file == self.file.get_untracked() {
            return;
        }
        let handler = self.file_request_handler.borrow().clone();
        match handler {
            Some(handler) => handler.call(file),
            None => self.set_file(file),
        }
    }
    pub fn set_file(&self, file: Str) {
        rx::batch(|| {
            self.file.set(file);
            self.dirty.set(false);
        });
    }
    pub fn set_file_request_handler(&self, handler: Option<Callback<Str>>) {
        self.file_request_handler.replace(handler);
    }

    pub fn window(&self) -> Option<Window> {
        self.window.borrow().clone()
    }
    pub fn set_window(&self, window: Window) {
        self.window.replace(Some(window));
    }

    /// Writes what was typed and not stored yet.
    pub fn flush_writes(&self) {
        let flusher = self.write_flusher.borrow().clone();
        if let Some(flusher) = flusher {
            flusher();
        }
    }
    pub fn set_write_flusher(&self, flusher: Option<Rc<dyn Fn()>>) {
        self.write_flusher.replace(flusher);
    }
    /// Unless another one took its place.
    pub fn forget_write_flusher(&self, flusher: &Rc<dyn Fn()>) {
        if self.write_flusher.borrow().as_ref().is_some_and(|current| Rc::ptr_eq(current, flusher)) {
            self.write_flusher.take();
        }
    }
}
