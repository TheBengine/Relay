// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tabs/TabKeyboardNavigation.ts

use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabListOrientation {
    Horizontal,
    Vertical,
    Both,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabNavigationDirection {
    Previous,
    Next,
    First,
    Last,
}

pub fn get_tab_navigation_direction(key: &str, orientation: TabListOrientation) -> Option<TabNavigationDirection> {
    use {TabListOrientation::*, TabNavigationDirection::*};
    match key {
        "Home" => Some(First),
        "End" => Some(Last),
        "ArrowLeft" if orientation != Vertical => Some(Previous),
        "ArrowRight" if orientation != Vertical => Some(Next),
        "ArrowUp" if orientation != Horizontal => Some(Previous),
        "ArrowDown" if orientation != Horizontal => Some(Next),
        _ => None,
    }
}

pub fn get_next_tab_index(current: Option<usize>, item_count: usize, direction: TabNavigationDirection) -> Option<usize> {
    let last = item_count.checked_sub(1)?;
    Some(match (direction, current.filter(|current| *current <= last)) {
        (TabNavigationDirection::First, _) | (TabNavigationDirection::Next, None) => 0,
        (TabNavigationDirection::Last, _) | (TabNavigationDirection::Previous, None) => last,
        (TabNavigationDirection::Next, Some(current)) => (current + 1) % item_count,
        (TabNavigationDirection::Previous, Some(current)) => current.checked_sub(1).unwrap_or(last),
    })
}

/// The tab at this place beside the one whose handler runs. Tabs are the first children of their list.
pub(crate) fn focus_tab(event: &KeyboardEvent, index: usize) {
    let tab = event.current_target().parent_element().and_then(|list| list.children().item(index as u32));
    if let Some(tab) = tab {
        let _ = tab.unchecked_into::<HtmlElement>().focus();
    }
}

#[cfg(test)]
mod tests {
    use super::{get_next_tab_index as next, TabNavigationDirection::*};

    #[test]
    fn goes_round() {
        assert_eq!([next(Some(2), 3, Next), next(Some(0), 3, Previous), next(Some(0), 3, Next)], [Some(0), Some(2), Some(1)]);
        assert_eq!([next(Some(1), 3, First), next(Some(1), 3, Last), next(None, 3, Next)], [Some(0), Some(2), Some(0)]);
        assert_eq!([next(None, 3, Previous), next(Some(9), 3, Next), next(Some(0), 0, Next)], [Some(2), Some(0), None]);
    }
}
