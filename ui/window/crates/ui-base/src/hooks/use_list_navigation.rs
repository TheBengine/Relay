// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useListNavigation.ts

use view::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NavigationDirection {
    Up,
    Down,
    Home,
    End,
}

/// Which row of a list of suggestions the keyboard is on, and which the mouse. `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub struct ListNavigation {
    selected: State<Option<usize>>,
    hovered: State<Option<usize>>,
    has_mouse_interacted: State<bool>,
    item_count: usize,
    initial_index: usize,
}

pub fn use_list_navigation(item_count: usize, initial_index: usize) -> ListNavigation {
    let default = default_index(item_count, initial_index);
    let list = ListNavigation {
        selected: use_state(|| default),
        hovered: use_state(|| None),
        has_mouse_interacted: use_state(|| false),
        item_count,
        initial_index,
    };
    use_effect((item_count, initial_index), move || {
        let selected = rx::untracked(|| list.selected.get());
        let last = item_count.checked_sub(1);
        list.selected.set(last.and_then(|last| selected.map_or(default, |selected| Some(selected.min(last)))));
    });
    list
}

fn default_index(item_count: usize, initial_index: usize) -> Option<usize> {
    item_count.checked_sub(1).map(|last| initial_index.min(last))
}

impl ListNavigation {
    /// `None` until the mouse has moved over a row.
    pub fn hover_index(self) -> Option<usize> {
        self.hovered.get().filter(|_| self.has_mouse_interacted.get())
    }
    pub fn mouse_enter(self, index: usize) {
        self.hovered.set(Some(index));
        self.has_mouse_interacted.set(true);
    }
    pub fn mouse_leave(self) {
        self.hovered.set(None);
    }
    pub fn reset(self) {
        self.selected.set(default_index(self.item_count, self.initial_index));
        self.hovered.set(None);
        self.has_mouse_interacted.set(false);
    }
}
