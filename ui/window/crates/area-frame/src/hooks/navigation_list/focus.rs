// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useNavigationList.ts (whose focus it is, and giving it back)

use super::keys::FocusableEdge;
use super::layout::{FocusTargetIdentity, NavigationLayout};
use super::row_elements::{
    focus_rendered_row, index_of_row, row_around, scroll_navigation_row_into_view, NavigationAlignment,
};
use super::Same;
use std::rc::Rc;
use ui::scroller::ScrollerHandle;
use view::prelude::*;

/// Focuses a row at once, or in the next frame when it is not there yet.
#[derive(Clone, Copy)]
pub(super) struct FocusNavigationRow(Ref<Option<Frame>>);

pub(super) fn use_navigation_focus_frame(navigation_node: Option<HtmlElement>) -> FocusNavigationRow {
    let frame = use_ref(|| None::<Frame>);
    use_layout_effect(navigation_node, move || move || frame.set(None));
    FocusNavigationRow(frame)
}

impl FocusNavigationRow {
    pub fn focus(
        self,
        navigation_node: Option<&HtmlElement>,
        index: usize,
        focusable_selector: &'static str,
        edge: FocusableEdge,
        should_focus: Rc<dyn Fn() -> bool>,
    ) -> bool {
        self.0.set(None);
        let Some(node) = navigation_node.cloned() else { return false };
        let focus = move || should_focus().then(|| focus_rendered_row(&node, index, focusable_selector, edge));
        match focus() {
            None => false,
            Some(true) => true,
            Some(false) => {
                self.0.set(Some(Frame::next(move |_| {
                    self.0.set(None);
                    focus();
                })));
                false
            }
        }
    }
}

/// The element of this list that has the focus, remembered beyond its removal from the page.
#[derive(Clone, Copy)]
pub(super) struct FocusReferences {
    pub focused_element: Ref<Option<HtmlElement>>,
    pub focused_row_key: Ref<Option<Str>>,
}

impl FocusReferences {
    fn clear(self) {
        self.focused_element.set(None);
        self.focused_row_key.set(None);
    }

    pub fn focused(self, event: &FocusEvent, layout: &NavigationLayout) {
        let Some(target) = event.target_element().and_then(|target| target.dyn_into::<HtmlElement>().ok()) else {
            return;
        };
        let row = row_around(&target).as_ref().and_then(index_of_row).and_then(|index| layout.rows.get(index));
        if let Some(row) = row {
            self.focused_element.set(Some(target));
            self.focused_row_key.set(Some(row.key.clone()));
        }
    }

    pub fn blurred(self, event: &FocusEvent) {
        let next = event.related_target().and_then(|next| next.dyn_into::<web::Node>().ok());
        if !next.is_some_and(|next| event.current_target().contains(Some(&next))) {
            self.clear();
        }
    }
}

fn is_body_focused() -> bool {
    dom::document().active_element().is_some_and(|active| &active == dom::body().as_ref())
}

pub(super) struct Reconciliation {
    pub active_focus_target_identity: Option<FocusTargetIdentity>,
    pub active_key: State<Option<Str>>,
    pub active_row_index: Option<usize>,
    pub focus: FocusReferences,
    pub focus_row: FocusNavigationRow,
    pub focusable_selector: &'static str,
    pub layout: Rc<NavigationLayout>,
    pub navigation_node: Option<HtmlElement>,
    pub preferred_active_key: Option<Str>,
    pub scroller: ScrollerHandle,
}

impl Reconciliation {
    /// The focused element was taken off the page and the focus fell to the body: the row that stands for it gets it.
    fn restore_owned_focus(&self, owned_row_key: &Str, index: usize, target_row_key: &Str) -> bool {
        let focus = self.focus;
        if focus.focused_row_key.with(|key| key.as_ref() != Some(owned_row_key)) {
            return false;
        }
        if focus.focused_element.with(|element| element.as_ref().is_none_or(|element| element.is_connected())) {
            return false;
        }
        let Some(node) = &self.navigation_node else { return false };
        if !is_body_focused() {
            focus.clear();
            return false;
        }
        focus.focused_row_key.set(Some(target_row_key.clone()));
        let target_row_key = target_row_key.clone();
        let should_focus = with!((target_row_key) move || {
            if focus.focused_row_key.with(|key| key.as_ref() != Some(&target_row_key)) {
                return false;
            }
            if !is_body_focused() {
                focus.clear();
                return false;
            }
            true
        });
        let edge = FocusableEdge::First;
        if !self.focus_row.focus(Some(node), index, self.focusable_selector, edge, Rc::new(should_focus)) {
            scroll_navigation_row_into_view(Some(node), index, NavigationAlignment::Auto, self.scroller);
        }
        true
    }

    fn run(self, active_key: Option<Str>) {
        let layout = &self.layout;
        if let (Some(key), Some(index)) = (&active_key, self.active_row_index) {
            if layout.is_focusable_row(index) {
                self.restore_owned_focus(key, index, key);
                return;
            }
        }
        let next_active_key = layout.resolve_active_key(self.preferred_active_key.as_ref());
        if next_active_key == active_key {
            return;
        }
        self.active_key.set(next_active_key.clone());
        if let (Some(key), Some(next_key)) = (&active_key, &next_active_key) {
            if layout.index_of(next_key).is_some_and(|index| self.restore_owned_focus(key, index, next_key)) {
                return;
            }
        }
        if self.focus.focused_row_key.get() == active_key {
            self.focus.clear();
        }
    }
}

pub(super) fn use_navigation_focus_reconciliation(list: Reconciliation) {
    let active_key = list.active_key.get();
    let deps = (
        (list.active_focus_target_identity.clone(), active_key.clone(), list.active_row_index),
        (list.focusable_selector, Same(list.layout.clone()), list.navigation_node.clone()),
        (list.preferred_active_key.clone(), list.scroller),
    );
    use_layout_effect(deps, move || list.run(active_key));
}
