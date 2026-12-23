// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/toast/ToastAnchor.ts

use std::cell::RefCell;
use view::prelude::*;

thread_local! { static ANCHORS: RefCell<Vec<HtmlElement>> = const { RefCell::new(Vec::new()) }; }

/// Toasts stand below this element as long as it is shown.
pub fn use_toast_anchor<E: JsCast + Clone + 'static>(element: Ref<Option<E>>) {
    use_layout_effect((), move || {
        let element: Option<HtmlElement> = element.get().map(JsCast::unchecked_into);
        if let Some(element) = &element {
            ANCHORS.with_borrow_mut(|anchors| anchors.push(element.clone()));
        }
        move || ANCHORS.with_borrow_mut(|anchors| anchors.retain(|known| Some(known) != element.as_ref()))
    });
}

pub fn toast_anchor_bottom() -> Option<f64> {
    ANCHORS.with_borrow(|anchors| {
        let shown = anchors.iter().filter(|element| element.is_connected());
        let rects = shown.map(|element| element.get_bounding_client_rect()).filter(|rect| rect.height() != 0.0);
        rects.fold(None, |bottom: Option<f64>, rect| Some(bottom.unwrap_or(0.0).max(rect.bottom())))
    })
}
