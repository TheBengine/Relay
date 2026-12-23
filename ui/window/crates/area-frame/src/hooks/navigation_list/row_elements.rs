// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useNavigationList.ts (the rows' elements)

use super::keys::FocusableEdge;
use super::layout::NavigationLayout;
use rustc_hash::FxHashMap;
use ui::scroller::{Alignment, Reveal, ScrollerHandle};
use ui::unread_indicators::{FloatingUnreadTargetBounds, VerticalEdge};
use view::prelude::*;
use view::web::Element;

/// Within the scrolled content.
pub type NavigationRowBounds = FloatingUnreadTargetBounds;

const NAVIGATION_INDEX_ATTRIBUTE: &str = "data-navigation-index";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavigationAlignment {
    /// Only as far as needed.
    Auto,
    End,
    Start,
}
/// `resolveNavigationAlignment`
impl From<VerticalEdge> for NavigationAlignment {
    fn from(edge: VerticalEdge) -> Self {
        match edge {
            VerticalEdge::Top => Self::Start,
            VerticalEdge::Bottom => Self::End,
        }
    }
}
impl From<NavigationAlignment> for Alignment {
    fn from(alignment: NavigationAlignment) -> Self {
        match alignment {
            NavigationAlignment::Auto => Alignment::Nearest,
            NavigationAlignment::End => Alignment::End,
            NavigationAlignment::Start => Alignment::Start,
        }
    }
}

fn row_node(navigation_node: &HtmlElement, index: usize) -> Option<HtmlElement> {
    let found = navigation_node.query_selector(&format!("[{NAVIGATION_INDEX_ATTRIBUTE}=\"{index}\"]"));
    found.ok().flatten().map(JsCast::unchecked_into)
}

/// The row that something in it belongs to.
pub(super) fn row_around(element: &Element) -> Option<Element> {
    element.closest(&format!("[{NAVIGATION_INDEX_ATTRIBUTE}]")).ok().flatten()
}

pub(super) fn index_of_row(row: &Element) -> Option<usize> {
    row.get_attribute(NAVIGATION_INDEX_ATTRIBUTE)?.parse().ok()
}

pub(super) fn focusable_elements(row: &Element, selector: &str) -> Vec<HtmlElement> {
    let Ok(found) = row.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|index| found.item(index)).map(JsCast::unchecked_into).collect()
}

pub(super) fn focus_rendered_row(
    navigation_node: &HtmlElement,
    index: usize,
    focusable_selector: &str,
    edge: FocusableEdge,
) -> bool {
    let Some(row) = row_node(navigation_node, index) else { return false };
    let mut focusable = focusable_elements(&row, focusable_selector).into_iter();
    let target = match edge {
        FocusableEdge::First => focusable.next(),
        FocusableEdge::Last => focusable.last(),
    };
    let Some(target) = target else { return false };
    let _ = target.focus();
    dom::document().active_element().as_ref() == Some(&*target)
}

pub(super) fn scroll_navigation_row_into_view(
    navigation_node: Option<&HtmlElement>,
    index: usize,
    align: NavigationAlignment,
    scroller: ScrollerHandle,
) -> bool {
    if scroller.viewport().is_none() {
        return false;
    }
    let Some(node) = navigation_node.and_then(|navigation_node| row_node(navigation_node, index)) else { return false };
    scroller.reveal_element(&node, Reveal { alignment: Some(align.into()), ..Reveal::default() });
    true
}

/// Where a node stands in what `scroll_node` scrolls, if it is in there.
pub(crate) fn bounds_within(scroll_node: &HtmlElement, node: &HtmlElement) -> Option<NavigationRowBounds> {
    if !node.is_connected() || !scroll_node.contains(Some(node)) {
        return None;
    }
    let rect = node.get_bounding_client_rect();
    let above = dom::scroll_top(scroll_node) - scroll_node.get_bounding_client_rect().top();
    Some(NavigationRowBounds { top: above + rect.top(), bottom: above + rect.bottom() })
}

pub(super) fn resolve_navigation_row_bounds(
    keys: &[Str],
    navigation_node: Option<&HtmlElement>,
    layout: &NavigationLayout,
    scroller: ScrollerHandle,
) -> FxHashMap<Str, NavigationRowBounds> {
    let (Some(navigation_node), Some(scroll_node)) = (navigation_node, scroller.viewport()) else {
        return FxHashMap::default();
    };
    let bounds = keys.iter().filter_map(|key| {
        let node = row_node(navigation_node, layout.index_of(key)?)?;
        Some((key.clone(), bounds_within(&scroll_node, &node)?))
    });
    bounds.collect()
}
