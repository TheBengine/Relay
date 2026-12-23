// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/ContextMenu.ts

//! The menu that is open now. A window has one at most.

use super::keyboard_mode;
use ui_base::utils::pointer_activation_focus::should_restore_focus_to;
use view::prelude::*;

const OPEN: &str = "data-context-menu-open";
const FOCUSABLE: &str = "a[href],button:not([disabled]),input:not([disabled]):not([type=\"hidden\"]),select:not([disabled]),textarea:not([disabled]),[contenteditable=\"true\"],[tabindex]";

/// Which corner of the menu lies at the point.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MenuAlign {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// `None` leaves a value to the command that opens the menu.
#[derive(Clone, PartialEq, Default)]
pub struct ContextMenuConfig {
    pub on_close: Option<Callback>,
    /// True: the press was dealt with.
    pub on_backdrop_mouse_down: Option<Callback<MouseEvent, bool>>,
    /// Otherwise the focus goes back to where it was.
    pub keep_focus: bool,
    pub return_focus_target: Option<HtmlElement>,
    pub align: Option<MenuAlign>,
    pub track_dynamic_position: Option<bool>,
}

#[derive(Clone, PartialEq)]
pub struct ContextMenu {
    pub id: Str,
    pub x: f64,
    pub y: f64,
    /// What it belongs to; the menu of a mere point has nothing.
    pub target: Option<HtmlElement>,
    /// Gets what closes the menu.
    pub render: Callback<Callback, Node>,
    pub config: ContextMenuConfig,
}

#[derive(Clone, PartialEq)]
struct Entry {
    menu: ContextMenu,
    /// Where the focus goes afterwards.
    focus: Option<HtmlElement>,
    keyboard_mode: bool,
}

rx::store!(pub fn context_menu() -> ContextMenuState = ContextMenuState::default(););

#[derive(Default)]
pub struct ContextMenuState {
    entry: Obs<Option<Entry>>,
}

fn focus_return_target(target: Option<HtmlElement>) -> Option<HtmlElement> {
    let target = target?;
    if target.matches(FOCUSABLE) == Ok(true) {
        return Some(target);
    }
    let active = target.owner_document().and_then(|document| document.active_element());
    let active = active.and_then(|active| active.dyn_into::<HtmlElement>().ok());
    Some(active.filter(|active| target.contains(Some(active))).unwrap_or(target))
}

impl ContextMenuState {
    pub fn current(&self) -> Option<ContextMenu> {
        self.entry.with(|entry| entry.as_ref().map(|entry| entry.menu.clone()))
    }

    /// The one for this document: a window of its own shows its menus itself.
    pub fn in_document(&self, document: &web::Document) -> Option<ContextMenu> {
        self.current().filter(|menu| match &menu.target {
            Some(target) => target.owner_document().as_ref() == Some(document),
            None => *document == dom::document(),
        })
    }

    pub fn open(&self, menu: ContextMenu) {
        let keyboard_mode = keyboard_mode().enabled();
        let wanted = focus_return_target(menu.config.return_focus_target.clone().or_else(|| menu.target.clone()));
        let restores = wanted.is_none() || should_restore_focus_to(wanted.as_ref(), keyboard_mode);
        // One that is named gets the focus whenever it goes back at all.
        let focus = restores.then(|| menu.config.return_focus_target.clone().or(wanted)).flatten();
        if let Some(target) = &menu.target {
            let _ = target.set_attribute(OPEN, "true");
        }
        let replaced = untracked(|| self.entry.get());
        self.entry.set(Some(Entry { menu, focus, keyboard_mode }));
        if let Some(entry) = replaced {
            self.closed(entry, false);
        }
    }

    pub fn close(&self) {
        if let Some(entry) = untracked(|| self.entry.get()) {
            self.entry.set(None);
            self.closed(entry, true);
        }
    }

    pub fn close_by_id(&self, id: &str) {
        if untracked(|| self.current()).is_some_and(|menu| &*menu.id == id) {
            self.close();
        }
    }

    fn closed(&self, entry: Entry, restore_focus: bool) {
        let Entry { menu, focus, keyboard_mode: was_keyboard_mode } = entry;
        let current = untracked(|| self.current()).and_then(|menu| menu.target);
        if let Some(target) = menu.target.filter(|target| Some(target) != current.as_ref()) {
            let _ = target.remove_attribute(OPEN);
        }
        if let Some(on_close) = &menu.config.on_close {
            on_close.run();
        }
        let Some(focus) = focus.filter(|_| restore_focus && !menu.config.keep_focus) else { return };
        let focus_again = move || {
            if !focus.is_connected() {
                return;
            }
            let options = web::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = focus.focus_with_options(&options);
            if was_keyboard_mode {
                keyboard_mode().enter(false);
            }
        };
        // Once more later than in the source: what `on_close` changed is asked to be drawn only when the
        // handler is through, and must be on the page first. A place that is hidden by then gets no focus.
        view::queue_microtask(move || view::queue_microtask(focus_again));
    }
}
