// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useNavigationList.ts

//! A list that the arrow keys go through row by row, whatever the rows are, and
//! that keeps the focus when the focused row is drawn anew.

mod focus;
mod keys;
mod layout;
mod row_elements;

pub use layout::{FocusTargetIdentity, NavigationListPosition, NavigationRow};
pub(crate) use row_elements::bounds_within;
pub use row_elements::{NavigationAlignment, NavigationRowBounds};

use focus::{use_navigation_focus_frame, use_navigation_focus_reconciliation, FocusReferences, Reconciliation};
use keys::{handle_navigation_key, FocusableEdge};
use layout::{use_navigation_layout, NavigationLayout};
use row_elements::{resolve_navigation_row_bounds, scroll_navigation_row_into_view};
use rustc_hash::FxHashMap;
use std::rc::Rc;
use ui::hooks_shared::Shared;
use ui::scroller::ScrollerHandle;
use view::prelude::*;

pub struct NavigationListOptions {
    pub scroller: ScrollerHandle,
    pub rows: Shared<NavigationRow>,
    pub focusable_selector: &'static str,
    pub keyboard_navigation_enabled: bool,
    pub preferred_active_key: Option<Str>,
}

/// Each row's element needs `data-navigation-index={index}`.
#[derive(Clone)]
pub struct NavigationList {
    /// Goes up when rows come, go or change places.
    pub layout_revision: u64,
    /// For `ref={}` of the element around the rows.
    pub navigation_ref: Callback<Option<web::Element>>,
    pub on_key_down_capture: Callback<KeyboardEvent>,
    pub on_focus_capture: Callback<FocusEvent>,
    pub on_blur_capture: Callback<FocusEvent>,
    pub get_row_bounds: Callback<Vec<Str>, FxHashMap<Str, NavigationRowBounds>>,
    /// Answers whether the row is there.
    pub scroll_to_key: Callback<(Str, NavigationAlignment), bool>,
    layout: Rc<NavigationLayout>,
}

impl NavigationList {
    /// The row's place among those that can have the focus.
    pub fn row_list_position(&self, index: usize) -> Option<NavigationListPosition> {
        self.layout.list_position(index)
    }
}

pub fn use_navigation_list(options: NavigationListOptions) -> NavigationList {
    let NavigationListOptions {
        scroller,
        rows,
        focusable_selector,
        keyboard_navigation_enabled,
        preferred_active_key,
    } = options;
    let navigation_node = use_state(|| None::<HtmlElement>);
    let active_key = use_state(|| preferred_active_key.clone());
    let (layout, layout_revision) = use_navigation_layout(&rows);
    let node = navigation_node.get();
    let active_row_index = active_key.get().and_then(|key| layout.index_of(&key));
    let active_focus_target_identity =
        active_row_index.and_then(|index| Some(rows.get(index)?.focus_target_identity.clone()));
    let focus = FocusReferences { focused_element: use_ref(|| None), focused_row_key: use_ref(|| None) };
    let focus_row = use_navigation_focus_frame(node.clone());
    let layout_deps = (Same(layout.clone()), node.clone(), scroller);

    let on_key_down_capture = use_callback(
        (layout_deps.clone(), active_row_index, focusable_selector, keyboard_navigation_enabled),
        with!((layout, node) move |event: KeyboardEvent| {
            let move_focus = |row_index: usize, edge: FocusableEdge| {
                let Some(row) = layout.rows.get(row_index) else { return };
                active_key.set(Some(row.key.clone()));
                scroll_navigation_row_into_view(node.as_ref(), row_index, NavigationAlignment::Auto, scroller);
                focus_row.focus(node.as_ref(), row_index, focusable_selector, edge, Rc::new(|| true));
            };
            if keyboard_navigation_enabled {
                handle_navigation_key(&event, active_row_index, &layout, focusable_selector, move_focus);
            }
        }),
    );
    let on_focus_capture = use_callback(
        Same(layout.clone()),
        with!((layout) move |event: FocusEvent| {
            focus.focused(&event, &layout);
            if let Some(row_key) = focus.focused_row_key.get() {
                active_key.set(Some(row_key));
            }
        }),
    );
    let on_blur_capture = use_callback((), move |event: FocusEvent| focus.blurred(&event));
    let get_row_bounds = use_callback(
        layout_deps.clone(),
        with!((layout, node) move |keys: Vec<Str>| {
            resolve_navigation_row_bounds(&keys, node.as_ref(), &layout, scroller)
        }),
    );
    let scroll_to_key = use_callback(
        layout_deps,
        with!((layout, node) move |(key, align): (Str, NavigationAlignment)| {
            let Some(index) = layout.index_of(&key) else { return false };
            scroll_navigation_row_into_view(node.as_ref(), index, align, scroller)
        }),
    );
    use_navigation_focus_reconciliation(Reconciliation {
        active_focus_target_identity,
        active_key,
        active_row_index,
        focus,
        focus_row,
        focusable_selector,
        layout: layout.clone(),
        navigation_node: node,
        preferred_active_key,
        scroller,
    });
    NavigationList {
        layout_revision,
        navigation_ref: use_callback((), move |element: Option<web::Element>| {
            navigation_node.set(element.map(JsCast::unchecked_into));
        }),
        on_key_down_capture,
        on_focus_capture,
        on_blur_capture,
        get_row_bounds,
        scroll_to_key,
        layout,
    }
}

/// Dependencies compare the layout as an object.
#[derive(Clone)]
struct Same(Rc<NavigationLayout>);
impl PartialEq for Same {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
