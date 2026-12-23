// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useListNavigation.ts

use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavigationDirection {
    Up,
    Down,
    Home,
    End,
}

/// The place in a list that the keyboard is at, and the one the mouse is over. `Copy`. -1 is nowhere.
#[derive(Clone, Copy, PartialEq)]
pub struct ListNavigation {
    item_count: i32,
    initial_index: i32,
    selected_index: State<i32>,
    hover_index: State<i32>,
    has_mouse_interacted: State<bool>,
}

fn default_index(initial_index: i32, count: i32) -> i32 {
    if count <= 0 { -1 } else { initial_index.min(count - 1).max(0) }
}

fn index_after(direction: NavigationDirection, index: i32, count: i32) -> i32 {
    if count == 0 {
        return index;
    }
    match direction {
        NavigationDirection::Down if index + 1 >= count => 0,
        NavigationDirection::Down => index + 1,
        NavigationDirection::Up if index < 1 => count - 1,
        NavigationDirection::Up => index - 1,
        NavigationDirection::Home => 0,
        NavigationDirection::End => count - 1,
    }
}

fn index_within(initial_index: i32, index: i32, count: i32) -> i32 {
    if count <= 0 || index < 0 { default_index(initial_index, count) } else { index.min(count - 1) }
}

pub fn use_list_navigation(item_count: usize, initial_index: i32) -> ListNavigation {
    let item_count = item_count as i32;
    let selected_index = use_state(|| default_index(initial_index, item_count));
    let list = ListNavigation {
        item_count,
        initial_index,
        selected_index,
        hover_index: use_state(|| -1),
        has_mouse_interacted: use_state(|| false),
    };
    use_effect((initial_index, item_count), move || {
        selected_index.update(|index| *index = index_within(initial_index, *index, item_count));
    });
    list
}

impl ListNavigation {
    pub fn keyboard_focus_index(self) -> i32 {
        self.selected_index.get()
    }
    pub fn hover_index_for_render(self) -> i32 {
        if self.has_mouse_interacted.get() { self.hover_index.get() } else { -1 }
    }
    pub fn handle_keyboard_navigation(self, direction: NavigationDirection) {
        self.selected_index.update(|index| *index = index_after(direction, *index, self.item_count));
    }
    pub fn handle_mouse_enter(self, index: i32) {
        self.hover_index.set(index);
        self.has_mouse_interacted.set(true);
    }
    pub fn handle_mouse_leave(self) {
        self.hover_index.set(-1);
    }
    pub fn reset(self) {
        self.selected_index.set(default_index(self.initial_index, self.item_count));
        self.hover_index.set(-1);
        self.has_mouse_interacted.set(false);
    }
    pub fn set_selected_index(self, index: i32) {
        self.selected_index.set(index);
    }
}

#[cfg(test)]
mod tests {
    use super::NavigationDirection::*;
    use super::*;

    #[test]
    fn goes_round() {
        assert_eq!([Down, Up, Home, End].map(|way| index_after(way, 2, 3)), [0, 1, 0, 2]);
        assert_eq!([Down, Up, Home, End].map(|way| index_after(way, -1, 3)), [0, 2, 0, 2]);
        assert_eq!(index_after(Down, -1, 0), -1);
    }

    #[test]
    fn stays_within() {
        assert_eq!(default_index(5, 3), 2);
        assert_eq!(default_index(0, 0), -1);
        assert_eq!(index_within(1, -1, 3), 1);
        assert_eq!(index_within(0, 7, 3), 2);
        assert_eq!(index_within(0, 7, 0), -1);
    }
}
