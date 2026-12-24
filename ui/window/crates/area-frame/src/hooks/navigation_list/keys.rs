// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useNavigationList.ts (the keys)

use super::layout::NavigationLayout;
use super::row_elements::{focusable_elements, index_of_row, row_around};
use ui_base::utils::input_focus::is_text_entry;
use view::prelude::*;
use view::web::Element;

/// Which of several focusable things in one row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum FocusableEdge {
    First,
    Last,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NavigationKey {
    ArrowDown,
    ArrowUp,
    Home,
    End,
}

impl NavigationKey {
    fn parse(key: &str) -> Option<Self> {
        match key {
            "ArrowDown" => Some(Self::ArrowDown),
            "ArrowUp" => Some(Self::ArrowUp),
            "Home" => Some(Self::Home),
            "End" => Some(Self::End),
            _ => None,
        }
    }

    fn focusable_edge(self) -> FocusableEdge {
        match self {
            Self::ArrowUp | Self::End => FocusableEdge::Last,
            Self::ArrowDown | Self::Home => FocusableEdge::First,
        }
    }

    /// `count` is not 0.
    fn next_position(self, current: Option<usize>, count: usize) -> usize {
        match (self, current) {
            (Self::Home, _) | (Self::ArrowDown, None) => 0,
            (Self::End, _) | (Self::ArrowUp, None) => count - 1,
            (Self::ArrowDown, Some(current)) => (current + 1) % count,
            (Self::ArrowUp, Some(current)) => (current + count - 1) % count,
        }
    }
}

/// An open folder is one row with several things to focus.
fn focus_within_row(key: NavigationKey, target: &Element, row: &Element, focusable_selector: &str) -> bool {
    let focusable = focusable_elements(row, focusable_selector);
    let Some(current) = target.closest(focusable_selector).ok().flatten() else { return false };
    let Some(index) = focusable.iter().position(|element| **element == current) else { return false };
    let next = match key {
        NavigationKey::ArrowDown => focusable.get(index + 1),
        NavigationKey::ArrowUp => index.checked_sub(1).and_then(|index| focusable.get(index)),
        NavigationKey::Home | NavigationKey::End => None,
    };
    if let Some(next) = next {
        let _ = next.focus();
    }
    next.is_some()
}

pub(super) fn handle_navigation_key(
    event: &KeyboardEvent,
    active_row_index: Option<usize>,
    layout: &NavigationLayout,
    focusable_selector: &str,
    move_focus: impl FnOnce(usize, FocusableEdge),
) {
    let Some(key) = NavigationKey::parse(&event.key()) else { return };
    let target = event.target_element();
    if target.as_ref().and_then(|target| target.dyn_ref::<HtmlElement>()).is_some_and(|active| is_text_entry(active)) {
        return;
    }
    let focusable_rows = &layout.focusable_row_indexes;
    if focusable_rows.is_empty() {
        return;
    }
    let row = target.as_ref().and_then(row_around);
    if let (Some(target), Some(row)) = (&target, &row) {
        if focus_within_row(key, target, row, focusable_selector) {
            event.prevent_default();
            event.stop_propagation();
            return;
        }
    }
    let current = row.as_ref().and_then(index_of_row).or(active_row_index);
    let position = current.and_then(|index| layout.focus_position(index));
    let next = focusable_rows[key.next_position(position, focusable_rows.len())];
    event.prevent_default();
    event.stop_propagation();
    move_focus(next, key.focusable_edge());
}

#[cfg(test)]
mod tests {
    use super::NavigationKey::*;

    #[test]
    fn next_position() {
        assert_eq!([ArrowDown, ArrowUp, Home, End].map(|key| key.next_position(Some(2), 3)), [0, 1, 0, 2]);
        assert_eq!([ArrowDown, ArrowUp, Home, End].map(|key| key.next_position(Some(0), 3)), [1, 2, 0, 2]);
        assert_eq!([ArrowDown, ArrowUp, Home, End].map(|key| key.next_position(None, 3)), [0, 2, 0, 2]);
    }
}
